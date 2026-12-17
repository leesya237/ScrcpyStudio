using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace ScrcpyGui;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        ApplicationConfiguration.Initialize();
        Application.Run(new MainForm());
    }
}

internal sealed record DeviceEntry(string Model, string Target, string Mode, string State, bool NeedsConnect);

internal sealed record MirrorSettings(
    string Bitrate,
    string MaxFps,
    string MaxSize,
    string Codec,
    bool TurnScreenOff,
    bool StayAwake,
    bool NoAudio
);

internal sealed class ScrcpyEngine : IDisposable
{
    private static readonly Regex MdnsRegex =
        new(@"_adb-tls-connect\._tcp\.?\s+(\d+\.\d+\.\d+\.\d+:\d+)", RegexOptions.Compiled);

    private readonly string _baseDir = AppContext.BaseDirectory;
    private readonly string _cacheDir = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "ScrcpyGui",
        "bin"
    );
    private readonly SemaphoreSlim _lock = new(1, 1);
    private Process? _mirrorProc;

    public bool IsRunning => _mirrorProc is { HasExited: false };

    public string EnsureToolsReady()
    {
        if (File.Exists(Path.Combine(_baseDir, "adb.exe")) &&
            File.Exists(Path.Combine(_baseDir, "scrcpy.exe")) &&
            File.Exists(Path.Combine(_baseDir, "scrcpy-server")))
        {
            return _baseDir;
        }

        Assembly asm = Assembly.GetExecutingAssembly();
        string[] resources = asm.GetManifestResourceNames();
        if (resources.Length > 0)
        {
            Directory.CreateDirectory(_cacheDir);
            foreach (string resName in resources)
            {
                string fileName = GuessFileName(resName);
                if (string.IsNullOrWhiteSpace(fileName)) continue;

                string dest = Path.Combine(_cacheDir, fileName);
                using Stream? stream = asm.GetManifestResourceStream(resName);
                if (stream is null) continue;

                if (!File.Exists(dest) || new FileInfo(dest).Length != stream.Length)
                {
                    using var fs = File.Create(dest);
                    stream.CopyTo(fs);
                }
            }

            if (File.Exists(Path.Combine(_cacheDir, "adb.exe")) &&
                File.Exists(Path.Combine(_cacheDir, "scrcpy.exe")) &&
                File.Exists(Path.Combine(_cacheDir, "scrcpy-server")))
            {
                return _cacheDir;
            }
        }

        return string.Empty;
    }

    private static string GuessFileName(string manifestName)
    {
        string[] knownExts = { ".exe", ".dll", ".jar" };
        foreach (string ext in knownExts)
        {
            int idx = manifestName.LastIndexOf(ext, StringComparison.OrdinalIgnoreCase);
            if (idx > 0)
            {
                int end = idx + ext.Length;
                int start = manifestName.LastIndexOf('.', idx - 1);
                return start >= 0 ? manifestName[(start + 1)..end] : manifestName[..end];
            }
        }

        if (manifestName.EndsWith("scrcpy-server", StringComparison.OrdinalIgnoreCase))
            return "scrcpy-server";

        return string.Empty;
    }

    private string ToolPath(string binDir, string exeName)
    {
        if (!string.IsNullOrEmpty(binDir))
        {
            string candidate = Path.Combine(binDir, exeName);
            if (File.Exists(candidate)) return candidate;
        }
        return exeName;
    }

    public async Task<List<DeviceEntry>> ScanAsync(CancellationToken ct = default)
    {
        await _lock.WaitAsync(ct);
        try
        {
            string binDir = EnsureToolsReady();
            string adb = ToolPath(binDir, "adb.exe");
            var list = new List<DeviceEntry>();
            var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

            var (_, devOut) = await RunAsync(adb, new[] { "devices", "-l" }, 4000, ct);
            foreach (string line in devOut.Split('\n', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries))
            {
                if (line.StartsWith("List of devices", StringComparison.OrdinalIgnoreCase) ||
                    line.StartsWith("* daemon", StringComparison.OrdinalIgnoreCase))
                    continue;

                string[] parts = line.Split(' ', StringSplitOptions.RemoveEmptyEntries);
                if (parts.Length < 2) continue;

                string serial = parts[0];
                string state = parts[1];
                string modelTag = parts.FirstOrDefault(p => p.StartsWith("model:", StringComparison.OrdinalIgnoreCase)) ?? "";
                string model = string.IsNullOrEmpty(modelTag) ? "Android Device" : modelTag[6..].Replace('_', ' ');
                string mode = serial.Contains(':') ? "Wi-Fi (ADB)" : "USB";

                seen.Add(serial);
                list.Add(new DeviceEntry(model, serial, mode, state, NeedsConnect: false));
            }

            var (_, mdnsOut) = await RunAsync(adb, new[] { "mdns", "services" }, 3000, ct);
            foreach (Match m in MdnsRegex.Matches(mdnsOut))
            {
                string ipPort = m.Groups[1].Value;
                if (!seen.Contains(ipPort))
                {
                    seen.Add(ipPort);
                    list.Add(new DeviceEntry("Wireless ADB", ipPort, "Wi-Fi (mDNS)", "discoverable", NeedsConnect: true));
                }
            }

            return list;
        }
        finally
        {
            _lock.Release();
        }
    }

    public async Task<(bool Ok, string Msg)> ConnectAndMirrorAsync(
        DeviceEntry device,
        MirrorSettings opts,
        Action? onExit,
        CancellationToken ct = default)
    {
        Stop();

        if (device.State is "unauthorized" or "offline")
            return (false, $"Device is {device.State}. Check USB/Wireless Debugging prompt on phone.");

        string binDir = EnsureToolsReady();
        string adb = ToolPath(binDir, "adb.exe");
        string scrcpy = ToolPath(binDir, "scrcpy.exe");

        if (device.NeedsConnect)
        {
            var (code, outText) = await RunAsync(adb, new[] { "connect", device.Target }, 6000, ct);
            if (code != 0 || (!outText.Contains("connected to", StringComparison.OrdinalIgnoreCase) &&
                             !outText.Contains("already connected", StringComparison.OrdinalIgnoreCase)))
                return (false, $"Connect failed: {outText.Trim()}");
        }

        var psi = new ProcessStartInfo
        {
            FileName = scrcpy,
            WorkingDirectory = string.IsNullOrEmpty(binDir) ? _baseDir : binDir,
            UseShellExecute = false,
            CreateNoWindow = true,
            EnableRaisingEvents = true
        };

        psi.ArgumentList.Add("-s");
        psi.ArgumentList.Add(device.Target);
        psi.ArgumentList.Add($"--video-bit-rate={opts.Bitrate}");
        psi.ArgumentList.Add($"--max-fps={opts.MaxFps}");

        if (int.TryParse(opts.MaxSize, out int px) && px > 0)
            psi.ArgumentList.Add($"--max-size={px}");

        if (!string.Equals(opts.Codec, "Auto", StringComparison.OrdinalIgnoreCase))
            psi.ArgumentList.Add($"--video-codec={opts.Codec.ToLowerInvariant()}");

        if (opts.TurnScreenOff) psi.ArgumentList.Add("--turn-screen-off");
        if (opts.StayAwake) psi.ArgumentList.Add("--stay-awake");
        if (opts.NoAudio) psi.ArgumentList.Add("--no-audio");

        var proc = new Process { StartInfo = psi, EnableRaisingEvents = true };
        proc.Exited += (_, _) =>
        {
            if (ReferenceEquals(_mirrorProc, proc)) _mirrorProc = null;
            proc.Dispose();
            onExit?.Invoke();
        };

        if (!proc.Start())
        {
            proc.Dispose();
            return (false, "Failed to start scrcpy.exe.");
        }

        _mirrorProc = proc;
        return (true, $"Mirroring {device.Model} ({device.Target})");
    }

    public void Stop()
    {
        try
        {
            if (_mirrorProc is { HasExited: false })
                _mirrorProc.Kill(entireProcessTree: true);
        }
        catch { }
        finally
        {
            _mirrorProc = null;
        }
    }

    private static async Task<(int Code, string Output)> RunAsync(
        string file,
        IEnumerable<string> args,
        int timeoutMs,
        CancellationToken outerCt)
    {
        using var cts = CancellationTokenSource.CreateLinkedTokenSource(outerCt);
        cts.CancelAfter(timeoutMs);

        var psi = new ProcessStartInfo
        {
            FileName = file,
            UseShellExecute = false,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            CreateNoWindow = true
        };
        foreach (string a in args) psi.ArgumentList.Add(a);

        using var proc = new Process { StartInfo = psi };
        try
        {
            proc.Start();
            Task<string> stdoutTask = proc.StandardOutput.ReadToEndAsync(cts.Token);
            Task<string> stderrTask = proc.StandardError.ReadToEndAsync(cts.Token);
            await proc.WaitForExitAsync(cts.Token);
            await Task.WhenAll(stdoutTask, stderrTask);
            string stdout = await stdoutTask;
            string stderr = await stderrTask;
            return (proc.ExitCode, string.IsNullOrWhiteSpace(stderr) ? stdout : $"{stdout}\n{stderr}");
        }
        catch (OperationCanceledException) when (!outerCt.IsCancellationRequested)
        {
            try { if (!proc.HasExited) proc.Kill(entireProcessTree: true); } catch { }
            return (-1, "Timed out");
        }
        catch (Exception ex)
        {
            return (-1, ex.Message);
        }
    }

    public void Dispose()
    {
        Stop();
        _lock.Dispose();
    }
}

internal sealed class MainForm : Form
{
    private readonly ScrcpyEngine _engine = new();
    private readonly System.Windows.Forms.Timer _timer = new() { Interval = 5000 };
    private readonly Panel _sidebar = new() { Dock = DockStyle.Left, Width = 252, Padding = new Padding(18, 22, 16, 18) };
    private readonly Panel _header = new() { Dock = DockStyle.Top, Height = 112, Padding = new Padding(34, 22, 30, 14) };
    private readonly Panel _footer = new() { Dock = DockStyle.Bottom, Height = 64, Padding = new Padding(28, 8, 26, 8) };
    private readonly Panel _content = new() { Dock = DockStyle.Fill, Padding = new Padding(30, 8, 28, 20), AutoScroll = true };
    private readonly Panel _pageHost = new() { Dock = DockStyle.Fill };
    private readonly Label _pageTitle = new() { AutoSize = true, Font = new Font("Segoe UI Semibold", 24f) };
    private readonly Label _pageSubtitle = new() { AutoSize = true, Font = new Font("Segoe UI", 11f) };
    private readonly Label _status = new() { AutoSize = true, Text = "Ready to mirror" };
    private readonly Label _deviceCount = new() { AutoSize = true, Font = new Font("Segoe UI Semibold", 13f) };
    private readonly Label _adbStatus = new() { AutoSize = true, Text = "●  ADB service ready" };
    private readonly Button _btnRefresh = new() { Text = "⟳   Refresh", Size = new Size(142, 48) };
    private readonly Button _btnStop = new() { Text = "■   Stop mirroring", Size = new Size(148, 40), Enabled = false };
    private readonly ComboBox _cboTheme = new() { DropDownStyle = ComboBoxStyle.DropDownList, Width = 120, Height = 38 };
    private readonly ComboBox _cboBitrate = MakeCombo("8 Mbps", "16 Mbps", "24 Mbps", "32 Mbps");
    private readonly ComboBox _cboFps = MakeCombo("30 FPS", "60 FPS", "90 FPS", "120 FPS");
    private readonly ComboBox _cboSize = MakeCombo("Native", "1920 px", "1600 px", "1280 px", "1024 px");
    private readonly ComboBox _cboCodec = MakeCombo("Auto", "H.264", "H.265");
    private readonly CheckBox _chkStayAwake = new() { Text = "Keep screen awake", Checked = true, AutoSize = true };
    private readonly CheckBox _chkScreenOff = new() { Text = "Turn screen off", AutoSize = true };
    private readonly CheckBox _chkNoAudio = new() { Text = "Disable audio", AutoSize = true };
    private readonly CheckBox _chkAutoRefresh = new() { Text = "Automatically refresh device list", Checked = true, AutoSize = true };
    private readonly ComboBox _cboRefreshInterval = MakeCombo("3 seconds", "5 seconds", "10 seconds", "30 seconds");
    private readonly List<DeviceEntry> _devices = new();
    private readonly Dictionary<string, Button> _mirrorButtons = new(StringComparer.OrdinalIgnoreCase);
    private readonly Dictionary<string, Button> _navButtons = new();
    private bool _busy, _dark = true, _closing;
    private string _currentPage = "Overview";
    private FlowLayoutPanel? _deviceCards;

    private static ComboBox MakeCombo(params string[] items)
    {
        var c = new ComboBox { DropDownStyle = ComboBoxStyle.DropDownList, Dock = DockStyle.Fill, IntegralHeight = false, Font = new Font("Segoe UI", 10.5f), Height = 38 };
        c.Items.AddRange(items);
        if (c.Items.Count > 0) c.SelectedIndex = Math.Min(1, c.Items.Count - 1);
        return c;
    }

    public MainForm()
    {
        Text = "scrcpy Studio";
        ClientSize = new Size(1485, 850);
        MinimumSize = new Size(1120, 760);
        StartPosition = FormStartPosition.CenterScreen;
        Font = new Font("Segoe UI", 10f);
        BackColor = Color.FromArgb(17, 25, 39);
        DoubleBuffered = true;
        BuildShell();
        WireEvents();
        Navigate("Overview");
        ApplyTheme(true);
    }

    private static Label L(string text, float size = 10, bool bold = false) => new()
    {
        Text = text,
        AutoSize = true,
        Font = new Font(bold ? "Segoe UI Semibold" : "Segoe UI", size),
        BackColor = Color.Transparent
    };

    private void BuildShell()
    {
        var brand = new Panel { Dock = DockStyle.Top, Height = 205 };
        var logo = L("▶", 48, true); logo.ForeColor = Color.DodgerBlue; logo.Location = new Point(72, 8);
        var brandName = L("scrcpy Studio", 17, true); brandName.Location = new Point(24, 98);
        var tagline = L("MIRROR  ·  MANAGE  ·  CONTROL", 8, true); tagline.Location = new Point(8, 137); tagline.ForeColor = Color.SlateGray;
        brand.Controls.AddRange(new Control[] { logo, brandName, tagline });
        var nav = new FlowLayoutPanel { Dock = DockStyle.Top, Height = 260, FlowDirection = FlowDirection.TopDown, WrapContents = false };
        foreach (string page in new[] { "Overview", "Devices", "Mirroring", "Settings" })
        {
            var b = new Button
            {
                Text = PageIcon(page) + "   " + page, Tag = page, Width = 205, Height = 54,
                TextAlign = ContentAlignment.MiddleLeft, FlatStyle = FlatStyle.Flat,
                Margin = new Padding(0, 4, 0, 4), Font = new Font("Segoe UI", 11f),
                Cursor = Cursors.Hand, TabStop = false
            };
            b.FlatAppearance.BorderSize = 0;
            b.Click += (_, _) => Navigate(page);
            _navButtons[page] = b;
            nav.Controls.Add(b);
        }
        var sideFoot = L("ⓘ  v1.0.0\n     Powered by scrcpy", 9);
        sideFoot.Dock = DockStyle.Bottom; sideFoot.Height = 54; sideFoot.ForeColor = Color.SlateGray;
        _sidebar.Controls.Add(sideFoot); _sidebar.Controls.Add(nav); _sidebar.Controls.Add(brand);

        var right = new FlowLayoutPanel { Dock = DockStyle.Right, Width = 320, FlowDirection = FlowDirection.RightToLeft, WrapContents = false, Padding = new Padding(0, 6, 0, 0) };
        _cboTheme.Items.AddRange(new object[] { "Dark theme", "Light theme" });
        _cboTheme.SelectedIndex = 0;
        right.Controls.Add(_cboTheme); right.Controls.Add(_btnRefresh);
        _pageTitle.Location = new Point(0, 8);
        _pageSubtitle.Location = new Point(4, 52);
        _pageSubtitle.ForeColor = Color.SlateGray;
        _header.Controls.Add(right); _header.Controls.Add(_pageTitle); _header.Controls.Add(_pageSubtitle);
        _content.Controls.Add(_pageHost);

        var leftFoot = new FlowLayoutPanel { Dock = DockStyle.Left, Width = 600, FlowDirection = FlowDirection.LeftToRight, WrapContents = false, Padding = new Padding(0, 14, 0, 0) };
        leftFoot.Controls.Add(L("●", 13, true)); leftFoot.Controls.Add(_status);
        leftFoot.Controls.Add(new Label { Width = 22 }); leftFoot.Controls.Add(_adbStatus);
        var rightFoot = new FlowLayoutPanel { Dock = DockStyle.Right, Width = 160, FlowDirection = FlowDirection.RightToLeft, Padding = new Padding(0, 8, 0, 0) };
        rightFoot.Controls.Add(_btnStop);
        _footer.Controls.Add(rightFoot); _footer.Controls.Add(leftFoot);
        Controls.Add(_content); Controls.Add(_header); Controls.Add(_footer); Controls.Add(_sidebar);
    }

    private static string PageIcon(string page) => page switch
    {
        "Overview" => "⌂", "Devices" => "▣", "Mirroring" => "▤", _ => "⚙"
    };

    private void Navigate(string page)
    {
        _currentPage = page;
        _pageHost.SuspendLayout();
        _pageHost.Controls.Clear();
        _pageTitle.Text = PageIcon(page) + "   " + (page == "Overview" ? "Device overview" : page);
        _pageSubtitle.Text = page switch
        {
            "Overview" => "Manage and mirror your Android devices",
            "Devices" => "View connection details and manage your Android devices",
            "Mirroring" => "Configure and control your mirroring session",
            _ => "Customize scrcpy Studio behavior and appearance"
        };
        foreach (var pair in _navButtons)
        {
            bool active = pair.Key == page;
            pair.Value.BackColor = active ? Color.FromArgb(18, 91, 190) : Color.Transparent;
            pair.Value.ForeColor = active ? Color.White : (_dark ? Color.Gainsboro : Color.FromArgb(35, 45, 60));
        }
        Control view = page switch
        {
            "Overview" => BuildOverviewPage(),
            "Devices" => BuildDevicesPage(),
            "Mirroring" => BuildMirroringPage(),
            _ => BuildSettingsPage()
        };
        view.Dock = DockStyle.Fill;
        _pageHost.Controls.Add(view);
        ThemeTree(view, _dark ? Color.FromArgb(239, 244, 252) : Color.FromArgb(25, 35, 52),
            _dark ? Color.FromArgb(42, 55, 77) : Color.FromArgb(247, 249, 252),
            _dark ? Color.FromArgb(31, 43, 64) : Color.White);
        _pageHost.ResumeLayout();
    }

    private Control Surface(string title, string subtitle = "")
    {
        var p = new Panel { Dock = DockStyle.Top, Height = 180, Padding = new Padding(22), Margin = new Padding(0, 0, 0, 16), BackColor = _dark ? Color.FromArgb(31, 43, 64) : Color.White };
        var h = L(title, 17, true); h.Location = new Point(22, 18); p.Controls.Add(h);
        if (!string.IsNullOrWhiteSpace(subtitle))
        {
            var s = L(subtitle, 10); s.Location = new Point(24, 49); s.ForeColor = Color.SlateGray; p.Controls.Add(s);
        }
        return p;
    }

    private Control BuildOverviewPage()
    {
        var root = new Panel { Dock = DockStyle.Fill, AutoScroll = true };
        var top = new Panel { Dock = DockStyle.Top, Height = 48 };
        _deviceCount.Text = $"Connected devices ({_devices.Count})";
        _deviceCount.Location = new Point(24, 8);
        top.Controls.Add(_deviceCount);
        _deviceCards = new FlowLayoutPanel { Dock = DockStyle.Top, Height = 218, AutoScroll = true, WrapContents = false, FlowDirection = FlowDirection.LeftToRight, Padding = new Padding(0, 2, 0, 8) };
        RenderDeviceCards();
        var settings = BuildMirrorSettingsCard(210);
        root.Controls.Add(settings); root.Controls.Add(_deviceCards); root.Controls.Add(top);
        return root;
    }

    private Control BuildDevicesPage()
    {
        var root = new Panel { Dock = DockStyle.Fill, AutoScroll = true };
        var intro = L("Your Android devices", 17, true); intro.Location = new Point(4, 4);
        var hint = L("Connected USB devices and discoverable wireless ADB devices appear here.", 10);
        hint.Location = new Point(6, 34); hint.ForeColor = Color.SlateGray;
        _deviceCards = new FlowLayoutPanel { Location = new Point(0, 72), Size = new Size(1080, 620), Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right, AutoScroll = true, WrapContents = true, Padding = new Padding(0, 8, 0, 8) };
        RenderDeviceCards();
        root.Controls.Add(_deviceCards); root.Controls.Add(hint); root.Controls.Add(intro);
        return root;
    }

    private Control BuildMirroringPage()
    {
        var root = new Panel { Dock = DockStyle.Fill, AutoScroll = true };
        var card = BuildMirrorSettingsCard(270); card.Dock = DockStyle.Top; root.Controls.Add(card);
        var session = (Panel)Surface("Mirroring session", "Start mirroring from the Devices page or choose a connected device below.");
        session.Height = 145; session.Dock = DockStyle.Top;
        var stop = new Button { Text = "■   Stop current session", Size = new Size(210, 42), Location = new Point(24, 82) };
        StyleButton(stop, Color.FromArgb(55, 70, 92), Color.White);
        stop.Click += (_, _) => { _engine.Stop(); _btnStop.Enabled = false; SetStatus("Mirroring stopped."); };
        session.Controls.Add(stop); root.Controls.Add(session);
        return root;
    }

    private Control BuildSettingsPage()
    {
        var root = new Panel { Dock = DockStyle.Fill, AutoScroll = true };
        var appearance = (Panel)Surface("Appearance", "Choose the look that works best for your desktop.");
        appearance.Height = 150;
        var themeLabel = L("Application theme", 10, true); themeLabel.Location = new Point(24, 82); appearance.Controls.Add(themeLabel);
        var theme = new ComboBox { DropDownStyle = ComboBoxStyle.DropDownList, Location = new Point(180, 76), Width = 180, Font = new Font("Segoe UI", 10.5f) };
        theme.Items.AddRange(new object[] { "Dark theme", "Light theme" });
        theme.SelectedIndex = _dark ? 0 : 1;
        theme.SelectedIndexChanged += (_, _) => { _cboTheme.SelectedIndex = theme.SelectedIndex; };
        appearance.Controls.Add(theme);

        var behavior = (Panel)Surface("Device discovery", "Control how often scrcpy Studio checks for connected devices.");
        behavior.Height = 160;
        _chkAutoRefresh.Location = new Point(24, 82); behavior.Controls.Add(_chkAutoRefresh);
        var intervalLabel = L("Refresh interval", 10, true); intervalLabel.Location = new Point(350, 83); behavior.Controls.Add(intervalLabel);
        _cboRefreshInterval.Location = new Point(480, 76); _cboRefreshInterval.Width = 180; behavior.Controls.Add(_cboRefreshInterval);

        var about = (Panel)Surface("About scrcpy Studio", "A desktop interface for managing Android devices with ADB and scrcpy.");
        about.Height = 125;
        var version = L("Version 1.0.0   ·   Powered by scrcpy", 10);
        version.Location = new Point(24, 82); version.ForeColor = Color.SlateGray; about.Controls.Add(version);
        root.Controls.Add(about); root.Controls.Add(behavior); root.Controls.Add(appearance);
        return root;
    }

    private Control BuildMirrorSettingsCard(int height)
    {
        var card = new Panel { Dock = DockStyle.Top, Height = height, Padding = new Padding(22), BackColor = _dark ? Color.FromArgb(31, 43, 64) : Color.White };
        var heading = L("⚙   Mirroring settings", 17, true); heading.Location = new Point(22, 16);
        var hint = L("Customize your mirroring experience", 10); hint.Location = new Point(25, 46); hint.ForeColor = Color.SlateGray;
        var fields = new TableLayoutPanel { Location = new Point(22, 78), Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right, Height = 72, Width = 1000, ColumnCount = 4, RowCount = 2 };
        for (int i = 0; i < 4; i++) fields.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 25));
        fields.RowStyles.Add(new RowStyle(SizeType.Absolute, 24));
        fields.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
        string[] labels = { "Bitrate", "Frame rate", "Resolution", "Codec" };
        ComboBox[] combos = { _cboBitrate, _cboFps, _cboSize, _cboCodec };
        for (int i = 0; i < 4; i++) { fields.Controls.Add(L(labels[i], 10), i, 0); fields.Controls.Add(combos[i], i, 1); }
        var toggles = new FlowLayoutPanel { Location = new Point(22, 160), Height = 38, Width = 1000, Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right, WrapContents = false };
        toggles.Controls.Add(_chkStayAwake); toggles.Controls.Add(_chkScreenOff); toggles.Controls.Add(_chkNoAudio);
        card.Controls.Add(toggles); card.Controls.Add(fields); card.Controls.Add(hint); card.Controls.Add(heading);
        return card;
    }

    private void RenderDeviceCards()
    {
        if (_deviceCards == null || _deviceCards.IsDisposed) return;
        _deviceCards.SuspendLayout();
        _deviceCards.Controls.Clear();
        _mirrorButtons.Clear();
        foreach (var d in _devices) _deviceCards.Controls.Add(CreateDeviceCard(d));
        if (_devices.Count == 0)
        {
            var empty = L("No devices found. Connect a phone or enable Wireless debugging.", 11);
            empty.Margin = new Padding(12, 24, 0, 0);
            _deviceCards.Controls.Add(empty);
        }
        _deviceCards.ResumeLayout();
    }

    private Control CreateDeviceCard(DeviceEntry d)
    {
        var card = new Panel { Width = 520, Height = 170, Margin = new Padding(0, 0, 18, 16), Padding = new Padding(18), BackColor = _dark ? Color.FromArgb(31, 43, 64) : Color.White };
        var phone = L("▯", 44, true); phone.ForeColor = Color.FromArgb(133, 174, 239); phone.Location = new Point(18, 28);
        var name = L(d.Model, 16, true); name.Location = new Point(100, 24);
        var mode = L(d.Mode + "   ·   " + d.Target, 9); mode.Location = new Point(102, 58); mode.ForeColor = Color.SlateGray;
        var state = L("●  " + (d.State == "device" ? "Connected" : d.State), 10, true);
        state.Location = new Point(102, 91);
        state.ForeColor = d.State == "device" ? Color.FromArgb(74, 201, 119) : Color.Orange;
        var mirror = new Button { Text = "▶  Mirror", Size = new Size(132, 44), Location = new Point(365, 100) };
        StyleButton(mirror, Color.FromArgb(24, 112, 242), Color.White);
        mirror.Enabled = d.State == "device" || d.NeedsConnect;
        mirror.Click += async (_, _) => await MirrorDeviceAsync(d);
        card.Controls.AddRange(new Control[] { phone, name, mode, state, mirror });
        _mirrorButtons[d.Target] = mirror;
        return card;
    }

    private void ApplyTheme(bool dark)
    {
        _dark = dark;
        Color bg = dark ? Color.FromArgb(17, 25, 39) : Color.FromArgb(244, 247, 251);
        Color surface = dark ? Color.FromArgb(31, 43, 64) : Color.White;
        Color fg = dark ? Color.FromArgb(239, 244, 252) : Color.FromArgb(25, 35, 52);
        Color input = dark ? Color.FromArgb(42, 55, 77) : Color.FromArgb(247, 249, 252);
        BackColor = bg; ForeColor = fg; _sidebar.BackColor = dark ? Color.FromArgb(20, 32, 51) : Color.FromArgb(232, 238, 247);
        _header.BackColor = bg; _content.BackColor = bg; _pageHost.BackColor = bg; _footer.BackColor = surface;
        _pageTitle.ForeColor = fg; _pageSubtitle.ForeColor = dark ? Color.SlateGray : Color.FromArgb(100, 116, 139);
        _cboTheme.BackColor = input; _cboTheme.ForeColor = fg;
        foreach (var b in _navButtons.Values)
            if (b.Tag?.ToString() != _currentPage) { b.BackColor = Color.Transparent; b.ForeColor = fg; }
        StyleButton(_btnRefresh, input, fg); StyleButton(_btnStop, input, fg);
        foreach (Control c in _pageHost.Controls) ThemeTree(c, fg, input, surface);
        Invalidate(true);
    }

    private static void ThemeTree(Control c, Color fg, Color input, Color surface)
    {
        if (c is Label l && l.ForeColor != Color.LimeGreen && l.ForeColor != Color.DodgerBlue && l.ForeColor != Color.Orange) l.ForeColor = fg;
        if (c is CheckBox cb) { cb.ForeColor = fg; cb.BackColor = Color.Transparent; }
        if (c is ComboBox combo) { combo.BackColor = input; combo.ForeColor = fg; }
        if (c is Panel p && p.BackColor != Color.Transparent) p.BackColor = surface;
        foreach (Control child in c.Controls) ThemeTree(child, fg, input, surface);
    }

    private static void StyleButton(Button b, Color back, Color fore)
    {
        b.BackColor = back; b.ForeColor = fore; b.FlatStyle = FlatStyle.Flat;
        b.FlatAppearance.BorderSize = 0; b.Cursor = Cursors.Hand;
        b.Font = new Font("Segoe UI Semibold", 10f);
        b.FlatAppearance.MouseOverBackColor = Color.FromArgb(52, 75, 110);
    }

    private void WireEvents()
    {
        _cboTheme.SelectedIndexChanged += (_, _) => ApplyTheme(_cboTheme.SelectedIndex == 0);
        _btnRefresh.Click += async (_, _) => await RefreshDevicesAsync();
        _btnStop.Click += (_, _) => { _engine.Stop(); _btnStop.Enabled = false; SetStatus("Mirroring stopped."); };
        _timer.Tick += async (_, _) => { if (!_busy && _chkAutoRefresh.Checked) await RefreshDevicesAsync(); };
        _cboRefreshInterval.SelectedIndexChanged += (_, _) =>
        {
            int[] seconds = { 3, 5, 10, 30 };
            if (_cboRefreshInterval.SelectedIndex >= 0) _timer.Interval = seconds[_cboRefreshInterval.SelectedIndex] * 1000;
        };
        Shown += async (_, _) => { await RefreshDevicesAsync(); _timer.Start(); };
        FormClosing += (_, _) => { _closing = true; _timer.Stop(); _timer.Dispose(); _engine.Dispose(); };
    }

    private MirrorSettings CurrentSettings()
    {
        string size = (_cboSize.SelectedItem?.ToString() ?? "Native").Replace(" px", "");
        string rate = (_cboBitrate.SelectedItem?.ToString() ?? "16 Mbps").Replace(" Mbps", "M");
        string fps = (_cboFps.SelectedItem?.ToString() ?? "60 FPS").Replace(" FPS", "");
        string codec = (_cboCodec.SelectedItem?.ToString() ?? "Auto").Replace(".", "");
        return new MirrorSettings(rate, fps, size, codec, _chkScreenOff.Checked, _chkStayAwake.Checked, _chkNoAudio.Checked);
    }

    private void SetStatus(string value)
    {
        if (_closing || IsDisposed) return;
        if (InvokeRequired) { BeginInvoke(new Action(() => SetStatus(value))); return; }
        _status.Text = value;
    }

    private async Task RefreshDevicesAsync()
    {
        if (_busy || _closing) return;
        _busy = true; _btnRefresh.Enabled = false; SetStatus("Scanning for Android devices…");
        try
        {
            var found = await _engine.ScanAsync();
            if (_closing || IsDisposed) return;
            _devices.Clear(); _devices.AddRange(found);
            RenderDeviceCards();
            _deviceCount.Text = $"Connected devices ({_devices.Count})";
            if (_currentPage == "Overview" || _currentPage == "Devices")
            {
                string page = _currentPage;
                Navigate(page);
            }
            SetStatus(_devices.Count == 0
                ? "No devices found · Connect a phone or enable Wireless debugging"
                : $"{_devices.Count} device(s) connected · ADB service ready");
        }
        catch (Exception ex) { SetStatus("Device scan failed: " + ex.Message); }
        finally
        {
            _busy = false;
            if (!_closing && !IsDisposed) _btnRefresh.Enabled = true;
        }
    }

    private async Task MirrorDeviceAsync(DeviceEntry device)
    {
        if (_busy) return;
        _busy = true; _btnRefresh.Enabled = false;
        try
        {
            SetStatus("Starting mirror session for " + device.Model + "…");
            var result = await _engine.ConnectAndMirrorAsync(device, CurrentSettings(), onExit: () =>
            {
                if (_closing || IsDisposed) return;
                try
                {
                    BeginInvoke(new Action(() =>
                    {
                        _btnStop.Enabled = false;
                        SetStatus("Mirroring session ended.");
                    }));
                }
                catch { }
            });
            SetStatus(result.Msg);
            _btnStop.Enabled = result.Ok && _engine.IsRunning;
        }
        catch (Exception ex) { SetStatus("Unable to start mirroring: " + ex.Message); }
        finally
        {
            _busy = false;
            if (!_closing && !IsDisposed) _btnRefresh.Enabled = true;
        }
    }
}