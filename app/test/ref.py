"""The same situations in the web version. Usage: ref.py <ui folder> <looks.json> <out> <scale> [channel]"""
import json, sys, pathlib
from playwright.sync_api import sync_playwright as P
ui, looks, out, scale = sys.argv[1:5]; channel = sys.argv[5] if len(sys.argv) > 5 else None
looks=json.load(open(looks,encoding="utf-8")); pathlib.Path(out).mkdir(parents=True,exist_ok=True)
STUB='''window.L={};window.S={version:"0.11.0",model:"sonnet",effort:"medium",keys:[6,32],moved:false,paused:false,startup:false,addon:{installed:true,folder:"",problem:"",then:""},update:null,shortcutTaken:false,updating:false};window.C="ready";
window.__TAURI__={event:{listen:(n,f)=>{L[n]=f}},core:{invoke:async(n,a)=>{if(n==="status")return JSON.parse(JSON.stringify(S));if(n==="claude_state")return C;if(n==="choose"&&a.what!=="keys")S[a.what]=a.value;return true}}};'''
sel=lambda i: "#%s [data-value=%s]"%tuple(i.split(":")) if ":" in i else "#"+i
with P() as p:
    b=p.chromium.launch(channel=channel)
    for page,kind in (("index","popup"),("settings","settings")):
        for l in looks[kind]:
            c=b.new_context(viewport={"width":460,"height":l.get("height",660)},device_scale_factor=float(scale),reduced_motion="reduce"); g=c.new_page()
            g.add_init_script(STUB); g.goto(pathlib.Path(ui,page+".html").resolve().as_uri()); g.add_style_tag(content=("html{background:#5a4438!important}" if kind=="popup" else "")+"*{caret-color:auto;animation:none!important;transition:none!important}")
            if kind=="popup": g.evaluate("L.room({payload:560})")
            for s in l["steps"]:
                if s[0]=="say": g.evaluate("([n,v])=>L[n]({payload:v})",[s[1],s[2]])
                elif s[0]=="status": g.evaluate("v=>{Object.assign(S,v,{addon:Object.assign({installed:true,folder:'',problem:'',then:''},v.addon||{})});L.status()}",s[1])
                elif s[0]=="claude": g.evaluate("v=>{C=v;return checkClaude()}",s[1])
                elif s[0]=="click": g.click(sel(s[1])); g.mouse.move(2,l.get("height",660)-5)
                elif s[0]=="hover": g.hover(sel(s[1]))
                elif s[0]=="key": g.keyboard.press(s[1])
                elif s[0]=="type": g.keyboard.type(s[1])
                g.wait_for_timeout(90)
            g.wait_for_timeout(250); g.screenshot(path="%s/%s-%s.png"%(out,kind[0],l["name"])); c.close()
