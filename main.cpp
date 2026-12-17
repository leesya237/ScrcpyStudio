#define UNICODE
#define _UNICODE
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <commctrl.h>
#include <uxtheme.h>
#include <string>
#include <vector>
#include <sstream>
#include <regex>
#include <algorithm>
#pragma comment(lib, "Comctl32.lib")
#pragma comment(lib, "UxTheme.lib")
struct Device{std::wstring model,target,mode,state;bool needsConnect=false;};
struct Settings{std::wstring bitrate=L"16M",fps=L"60",size=L"0",codec=L"";bool stay=true,screenOff=false,noAudio=false;};
static HINSTANCE gh;static HWND gw,gList,gStatus,gCount,gBitrate,gFps,gSize,gCodec,gStay,gOff,gAudio,gTheme,gAuto,gRefresh,gStop;
static std::vector<Device> devices;static HANDLE mirrorProc=nullptr;static bool dark=true,busy=false,closing=false,autoRefresh=true;
static COLORREF BG(){return dark?RGB(24,25,29):RGB(245,246,248);}static COLORREF SUR(){return dark?RGB(34,37,44):RGB(255,255,255);}static COLORREF FG(){return dark?RGB(238,241,246):RGB(30,36,45);}
static HFONT font=nullptr,titleFont=nullptr;
static std::wstring Base(){wchar_t p[MAX_PATH]{};GetModuleFileNameW(nullptr,p,MAX_PATH);std::wstring s=p;auto n=s.find_last_of(L"\\/");return n==s.npos?L".":s.substr(0,n);}
static std::wstring Tool(const wchar_t*n){return Base()+L"\\"+n;}
static std::wstring Q(const std::wstring&s){std::wstring o=L"\"";unsigned bs=0;for(auto c:s){if(c==L'\\'){++bs;continue;}if(c==L'"'){o.append(bs*2+1,L'\\');o+=c;bs=0;continue;}o.append(bs,L'\\');bs=0;o+=c;}o.append(bs*2,L'\\');return o+L"\"";}
static std::pair<DWORD,std::wstring> Run(const std::wstring&exe,const std::wstring&args,DWORD timeout=6000){
 SECURITY_ATTRIBUTES sa{sizeof(sa),nullptr,TRUE};HANDLE rd=nullptr,wr=nullptr;if(!CreatePipe(&rd,&wr,&sa,0))return{GetLastError(),L"Pipe error"};SetHandleInformation(rd,HANDLE_FLAG_INHERIT,0);
 STARTUPINFOW si{};si.cb=sizeof(si);si.dwFlags=STARTF_USESTDHANDLES|STARTF_USESHOWWINDOW;si.wShowWindow=SW_HIDE;si.hStdOutput=wr;si.hStdError=wr;si.hStdInput=GetStdHandle(STD_INPUT_HANDLE);
 PROCESS_INFORMATION pi{};std::wstring cmd=Q(exe)+L" "+args;BOOL ok=CreateProcessW(exe.c_str(),cmd.data(),nullptr,nullptr,TRUE,CREATE_NO_WINDOW,nullptr,Base().c_str(),&si,&pi);CloseHandle(wr);
 if(!ok){CloseHandle(rd);return{GetLastError(),L"Could not start "+exe+L". Keep the complete scrcpy runtime beside this app."};}
 DWORD wait=WaitForSingleObject(pi.hProcess,timeout);if(wait==WAIT_TIMEOUT){TerminateProcess(pi.hProcess,1);WaitForSingleObject(pi.hProcess,1000);}
 std::wstring out;char b[4096];DWORD got=0;while(ReadFile(rd,b,sizeof(b),&got,nullptr)&&got){int n=MultiByteToWideChar(CP_UTF8,0,b,(int)got,nullptr,0);if(n){std::wstring t(n,L'\0');MultiByteToWideChar(CP_UTF8,0,b,(int)got,t.data(),n);out+=t;}else for(DWORD i=0;i<got;i++)out+=(wchar_t)(unsigned char)b[i];}
 DWORD code=1;GetExitCodeProcess(pi.hProcess,&code);CloseHandle(rd);CloseHandle(pi.hThread);CloseHandle(pi.hProcess);if(wait==WAIT_TIMEOUT)return{WAIT_TIMEOUT,L"ADB command timed out"};return{code,out};
}
static bool Ready(){return GetFileAttributesW(Tool(L"adb.exe").c_str())!=INVALID_FILE_ATTRIBUTES&&GetFileAttributesW(Tool(L"scrcpy.exe").c_str())!=INVALID_FILE_ATTRIBUTES&&GetFileAttributesW(Tool(L"scrcpy-server").c_str())!=INVALID_FILE_ATTRIBUTES;}
static void Status(const std::wstring&s){if(gStatus&&!closing)SetWindowTextW(gStatus,s.c_str());}
static void Add(Device d){for(auto&x:devices)if(_wcsicmp(x.target.c_str(),d.target.c_str())==0)return;devices.push_back(d);}
static void Refresh(){
 if(busy||closing)return;busy=true;EnableWindow(gRefresh,FALSE);Status(L"Scanning USB and wireless devices...");devices.clear();
 if(!Ready()){Status(L"scrcpy runtime missing. Extract the complete release ZIP.");busy=false;EnableWindow(gRefresh,TRUE);return;}
 auto r=Run(Tool(L"adb.exe"),L"devices -l",5000);std::wistringstream in(r.second);std::wstring line;
 while(std::getline(in,line)){if(line.find(L"List of devices")==0||line.find(L"* daemon")==0)continue;std::wistringstream row(line);std::wstring serial,state,tok;row>>serial>>state;if(serial.empty()||state.empty())continue;std::wstring model=L"Android Device";while(row>>tok)if(tok.find(L"model:")==0){model=tok.substr(6);std::replace(model.begin(),model.end(),L'_',L' ');}Add({model,serial,serial.find(L':')!=serial.npos?L"Wi-Fi (ADB)":L"USB",state,false});}
 auto md=Run(Tool(L"adb.exe"),L"mdns services",3500);std::wregex rx(L"_adb-tls-connect\\._tcp\\.?\\s+(\\d+\\.\\d+\\.\\d+\\.\\d+:\\d+)");for(std::wsregex_iterator i(md.second.begin(),md.second.end(),rx),e;i!=e;++i)Add({L"Wireless ADB",(*i)[1].str(),L"Wi-Fi (mDNS)",L"discoverable",true});
 SendMessageW(gList,LB_RESETCONTENT,0,0);for(auto&d:devices){auto item=d.model+L"   |   "+d.mode+L"   |   "+d.target+L"   |   "+(d.state==L"device"?L"Connected":d.state);SendMessageW(gList,LB_ADDSTRING,0,(LPARAM)item.c_str());}
 if(devices.empty())SendMessageW(gList,LB_ADDSTRING,0,(LPARAM)L"No devices found. Enable USB or Wireless debugging.");wchar_t c[64];wsprintfW(c,L"Devices found: %d",(int)devices.size());SetWindowTextW(gCount,c);Status(devices.empty()?L"No devices found · Connect a phone or enable Wireless debugging":L"Scan complete · Select a device and start mirroring");busy=false;EnableWindow(gRefresh,TRUE);
}
static void Stop(){if(mirrorProc){DWORD c;if(GetExitCodeProcess(mirrorProc,&c)&&c==STILL_ACTIVE){TerminateProcess(mirrorProc,0);WaitForSingleObject(mirrorProc,2000);}CloseHandle(mirrorProc);mirrorProc=nullptr;}if(gStop)EnableWindow(gStop,FALSE);}
static Settings ReadSettings(){Settings s;int i=(int)SendMessageW(gBitrate,CB_GETCURSEL,0,0);const wchar_t*b[]={L"8M",L"16M",L"24M",L"32M"};if(i>=0&&i<4)s.bitrate=b[i];i=(int)SendMessageW(gFps,CB_GETCURSEL,0,0);const wchar_t*f[]={L"30",L"60",L"90",L"120"};if(i>=0&&i<4)s.fps=f[i];i=(int)SendMessageW(gSize,CB_GETCURSEL,0,0);const wchar_t*z[]={L"0",L"1920",L"1600",L"1280",L"1024"};if(i>=0&&i<5)s.size=z[i];i=(int)SendMessageW(gCodec,CB_GETCURSEL,0,0);if(i==1)s.codec=L"h264";if(i==2)s.codec=L"h265";s.stay=SendMessageW(gStay,BM_GETCHECK,0,0)==BST_CHECKED;s.screenOff=SendMessageW(gOff,BM_GETCHECK,0,0)==BST_CHECKED;s.noAudio=SendMessageW(gAudio,BM_GETCHECK,0,0)==BST_CHECKED;return s;}
static void Mirror(){int n=(int)SendMessageW(gList,LB_GETCURSEL,0,0);if(n<0||n>=(int)devices.size()){Status(L"Select a connected Android device first.");return;}Device d=devices[n];if(d.state==L"unauthorized"||d.state==L"offline"){Status(L"Device is "+d.state+L". Check the debugging authorization prompt.");return;}if(!Ready()){Status(L"scrcpy runtime files are missing.");return;}Stop();if(d.needsConnect){auto c=Run(Tool(L"adb.exe"),L"connect "+Q(d.target),7000);if(c.first!=0||(c.second.find(L"connected to")==c.second.npos&&c.second.find(L"already connected")==c.second.npos)){Status(L"Wireless connect failed: "+c.second);return;}}
 Settings s=ReadSettings();std::wstring args=L"-s "+Q(d.target)+L" --video-bit-rate="+s.bitrate+L" --max-fps="+s.fps;if(s.size!=L"0")args+=L" --max-size="+s.size;if(!s.codec.empty())args+=L" --video-codec="+s.codec;if(s.screenOff)args+=L" --turn-screen-off";if(s.stay)args+=L" --stay-awake";if(s.noAudio)args+=L" --no-audio";
 STARTUPINFOW si{};si.cb=sizeof(si);PROCESS_INFORMATION pi{};std::wstring exe=Tool(L"scrcpy.exe"),cmd=Q(exe)+L" "+args;if(!CreateProcessW(exe.c_str(),cmd.data(),nullptr,nullptr,FALSE,CREATE_NO_WINDOW,nullptr,Base().c_str(),&si,&pi)){Status(L"Could not start scrcpy.exe. Error "+std::to_wstring(GetLastError()));return;}CloseHandle(pi.hThread);mirrorProc=pi.hProcess;EnableWindow(gStop,TRUE);Status(L"Mirroring "+d.model+L" · "+d.target);
}
static HWND Make(HWND p,const wchar_t*cls,const wchar_t*t,DWORD style,int x,int y,int w,int h,int id=0){HWND c=CreateWindowExW(0,cls,t,WS_CHILD|WS_VISIBLE|style,x,y,w,h,p,(HMENU)(INT_PTR)id,gh,nullptr);SendMessageW(c,WM_SETFONT,(WPARAM)font,TRUE);return c;}
static void Label(HWND p,const wchar_t*t,int x,int y,int w,int h,HFONT f=nullptr){HWND c=Make(p,L"STATIC",t,SS_LEFT,x,y,w,h);if(f)SendMessageW(c,WM_SETFONT,(WPARAM)f,TRUE);}
static void Button(HWND p,const wchar_t*t,int x,int y,int w,int h,int id){HWND c=Make(p,L"BUTTON",t,BS_PUSHBUTTON|WS_TABSTOP,x,y,w,h,id);SetWindowTheme(c,L"Explorer",nullptr);}
static void Combo(HWND p,HWND&h,const wchar_t*const*items,int count,int x,int y,int w,int id,int sel){h=Make(p,WC_COMBOBOXW,L"",CBS_DROPDOWNLIST|WS_VSCROLL|WS_TABSTOP,x,y,w,220,id);for(int i=0;i<count;i++)SendMessageW(h,CB_ADDSTRING,0,(LPARAM)items[i]);SendMessageW(h,CB_SETCURSEL,sel,0);}
static void Build(HWND w){
 font=CreateFontW(18,0,0,0,FW_NORMAL,0,0,0,DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,DEFAULT_PITCH,L"Segoe UI");titleFont=CreateFontW(34,0,0,0,FW_SEMIBOLD,0,0,0,DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,DEFAULT_PITCH,L"Segoe UI");
 Label(w,L"scrcpy  STUDIO",26,22,220,36,titleFont);Label(w,L"ANDROID DEVICE MANAGER",28,65,220,22);Button(w,L"Overview",20,125,205,42,101);Button(w,L"Devices",20,174,205,42,102);Button(w,L"Mirroring",20,223,205,42,103);Button(w,L"Settings",20,272,205,42,104);Label(w,L"NATIVE WINDOWS APP · 2.0",25,730,220,24);
 Label(w,L"Your Android workspace",270,25,700,50,titleFont);Label(w,L"Manage devices and launch the official scrcpy mirroring engine.",274,78,780,28);
 gCount=Make(w,L"STATIC",L"Devices found: 0",SS_LEFT,274,132,450,30);Button(w,L"Refresh devices",1030,124,170,42,201);gRefresh=GetDlgItem(w,201);
 gList=Make(w,L"LISTBOX",L"",LBS_NOTIFY|WS_VSCROLL|WS_BORDER|LBS_NOINTEGRALHEIGHT,274,174,926,230,202);Label(w,L"Mirroring settings",274,430,400,32);
 const wchar_t*br[]={L"8 Mbps",L"16 Mbps",L"24 Mbps",L"32 Mbps"};const wchar_t*fps[]={L"30 FPS",L"60 FPS",L"90 FPS",L"120 FPS"};const wchar_t*sz[]={L"Native",L"1920 px",L"1600 px",L"1280 px",L"1024 px"};const wchar_t*co[]={L"Auto",L"H.264",L"H.265"};
 Label(w,L"Bitrate",274,472,150,24);Combo(w,gBitrate,br,4,274,498,160,301,1);Label(w,L"Frame rate",460,472,150,24);Combo(w,gFps,fps,4,460,498,160,302,1);Label(w,L"Resolution",646,472,150,24);Combo(w,gSize,sz,5,646,498,160,303,0);Label(w,L"Codec",832,472,150,24);Combo(w,gCodec,co,3,832,498,160,304,0);
 gStay=Make(w,L"BUTTON",L"Keep screen awake",BS_AUTOCHECKBOX,274,552,190,30,305);SendMessageW(gStay,BM_SETCHECK,BST_CHECKED,0);gOff=Make(w,L"BUTTON",L"Turn screen off",BS_AUTOCHECKBOX,470,552,170,30,306);gAudio=Make(w,L"BUTTON",L"Disable audio",BS_AUTOCHECKBOX,650,552,150,30,307);
 Button(w,L"Start mirroring",274,610,190,48,401);Button(w,L"Stop mirroring",480,610,170,48,402);gStop=GetDlgItem(w,402);EnableWindow(gStop,FALSE);
 gTheme=Make(w,L"BUTTON",L"Dark theme",BS_AUTOCHECKBOX,274,680,140,30,501);SendMessageW(gTheme,BM_SETCHECK,BST_CHECKED,0);gAuto=Make(w,L"BUTTON",L"Auto-refresh every 10 seconds",BS_AUTOCHECKBOX,440,680,260,30,502);SendMessageW(gAuto,BM_SETCHECK,BST_CHECKED,0);
 gStatus=Make(w,L"STATIC",L"Ready · Official scrcpy engine",SS_LEFT,270,770,900,28);
}
static void Paint(HWND w){PAINTSTRUCT ps;HDC dc=BeginPaint(w,&ps);RECT r;GetClientRect(w,&r);HBRUSH b=CreateSolidBrush(BG());FillRect(dc,&r,b);DeleteObject(b);RECT side{0,0,248,r.bottom};b=CreateSolidBrush(dark?RGB(29,30,35):RGB(235,237,240));FillRect(dc,&side,b);DeleteObject(b);RECT card{258,112,r.right-24,r.bottom-52};b=CreateSolidBrush(SUR());FillRect(dc,&card,b);DeleteObject(b);EndPaint(w,&ps);}
static LRESULT CALLBACK WndProc(HWND w,UINT m,WPARAM a,LPARAM l){
 switch(m){
 case WM_CREATE:Build(w);SetTimer(w,1,10000,nullptr);return 0;
 case WM_PAINT:Paint(w);return 0;case WM_ERASEBKGND:return 1;
 case WM_CTLCOLORSTATIC:case WM_CTLCOLORBTN:case WM_CTLCOLOREDIT:case WM_CTLCOLORLISTBOX:{HDC dc=(HDC)a;SetTextColor(dc,FG());SetBkColor(dc,(HWND)l==gList?SUR():BG());static HBRUSH b=nullptr;if(b)DeleteObject(b);b=CreateSolidBrush((HWND)l==gList?SUR():BG());return(LRESULT)b;}
 case WM_COMMAND:switch(LOWORD(a)){case 101:case 102:case 103:case 104:Status(LOWORD(a)==101?L"Overview":LOWORD(a)==102?L"Device manager":LOWORD(a)==103?L"Mirroring controls":L"Settings");return 0;case 201:Refresh();return 0;case 401:Mirror();return 0;case 402:Stop();Status(L"Mirroring stopped.");return 0;case 501:dark=SendMessageW(gTheme,BM_GETCHECK,0,0)==BST_CHECKED;InvalidateRect(w,nullptr,TRUE);return 0;case 502:autoRefresh=SendMessageW(gAuto,BM_GETCHECK,0,0)==BST_CHECKED;return 0;}break;
 case WM_TIMER:if(a==1&&autoRefresh)Refresh();if(mirrorProc){DWORD c;if(GetExitCodeProcess(mirrorProc,&c)&&c!=STILL_ACTIVE){CloseHandle(mirrorProc);mirrorProc=nullptr;EnableWindow(gStop,FALSE);Status(L"Mirroring session ended.");}}return 0;
 case WM_CLOSE:closing=true;KillTimer(w,1);Stop();DestroyWindow(w);return 0;case WM_DESTROY:PostQuitMessage(0);return 0;
 }return DefWindowProcW(w,m,a,l);
}
int WINAPI wWinMain(HINSTANCE h,HINSTANCE,PWSTR,int show){gh=h;INITCOMMONCONTROLSEX ic{sizeof(ic),ICC_STANDARD_CLASSES};InitCommonControlsEx(&ic);WNDCLASSEXW wc{sizeof(wc)};wc.lpfnWndProc=WndProc;wc.hInstance=h;wc.hCursor=LoadCursor(nullptr,IDC_ARROW);wc.hbrBackground=(HBRUSH)(COLOR_WINDOW+1);wc.lpszClassName=L"ScrcpyStudioNative";wc.hIcon=LoadIcon(nullptr,IDI_APPLICATION);RegisterClassExW(&wc);HWND w=CreateWindowExW(0,wc.lpszClassName,L"Scrcpy Studio",WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN,CW_USEDEFAULT,CW_USEDEFAULT,1280,880,nullptr,nullptr,h,nullptr);if(!w)return 1;ShowWindow(w,show);UpdateWindow(w);Refresh();MSG msg;while(GetMessageW(&msg,nullptr,0,0)>0){TranslateMessage(&msg);DispatchMessageW(&msg);}if(font)DeleteObject(font);if(titleFont)DeleteObject(titleFont);return(int)msg.wParam;}
