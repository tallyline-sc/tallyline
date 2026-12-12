// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Presentation of the offline specimen, in the same units as the token source.

pub(super) const FONTS: &str = r#"
@font-face{font-family:Plex;src:url(../crates/ui/assets/fonts/ibm-plex/IBMPlexSans-Regular.ttf)}
@font-face{font-family:Plex;font-weight:600;src:url(../crates/ui/assets/fonts/ibm-plex/IBMPlexSans-SemiBold.ttf)}
@font-face{font-family:Plex;font-weight:700;src:url(../crates/ui/assets/fonts/ibm-plex/IBMPlexSans-Bold.ttf)}
@font-face{font-family:Mono;src:url(../crates/ui/assets/fonts/jetbrains-mono/JetBrainsMonoNL-Regular.ttf)}
@font-face{font-family:Mono;font-weight:700;src:url(../crates/ui/assets/fonts/jetbrains-mono/JetBrainsMonoNL-Bold.ttf)}
"#;

pub(super) const CSS: &str = r#"
:root{--sans:Plex,system-ui,sans-serif;--mono:Mono,monospace;--line:var(--border-default)}
*{box-sizing:border-box;min-width:0}
body{margin:0;color:var(--text-primary);background:var(--surface-0);font:400 .875rem/1.43 var(--sans);overflow-wrap:anywhere}
::selection{background:var(--accent);color:var(--text-on-accent)}
:focus-visible,label:has(input:focus-visible){outline:2px solid var(--focus-ring);outline-offset:2px}
section:focus,label input:focus-visible{outline:none}
.sr,.skip:not(:focus),.switch input,.row input{position:absolute;width:1px;height:1px;clip-path:inset(50%);overflow:hidden}
.skip{display:none}
.skip:focus{position:fixed;top:8px;left:8px;z-index:2;padding:12px;background:var(--surface-1)}
h1,h2,h3,p,dl,dd,fieldset{margin:0}
h1{font-size:clamp(1.375rem,2.4vw,2rem);line-height:1.2}
h2,h3{font-size:1.125rem;font-weight:600;line-height:1.33}
a{color:var(--text-link);text-underline-offset:3px}
svg{vertical-align:middle;flex-shrink:0}
p,li{max-width:70ch;color:var(--text-secondary)}
strong,summary{font-weight:600}
b,code,dd{font-family:var(--mono)}
small,.muted,.note,.hint,code{font-size:.8125rem;color:var(--text-muted)}
.shell{display:grid;grid-template-columns:var(--size-sidebar) minmax(0,1fr)}
nav,header,.demo,.previews a,.box,details{background:var(--surface-1)}
nav{position:sticky;top:0;height:100dvh;overflow:auto;padding:16px;border-right:1px solid var(--line)}
.brand,nav a,header,label,.context,.tag,.flag,.hint,.change,.samples,.entry strong,.message strong{display:flex;align-items:center;gap:8px}
.brand{font-size:1.25rem;font-weight:700;margin-bottom:32px}
.brand img{border-radius:var(--radius-md)}
.eyebrow,.headings,.tag{font-size:.75rem;font-weight:600;text-transform:uppercase}
.eyebrow{display:block;color:var(--text-muted);margin:28px 12px 8px}
nav a,.previews a{text-decoration:none;color:var(--text-secondary);font-weight:600}
nav a{min-height:40px;padding:8px;border-left:var(--width-selection-mark,4px) solid transparent;gap:12px;margin:2px 0}
nav a:hover,.previews a:hover,.row:not(.headings):hover,summary:hover{background:var(--row-hover-bg);color:var(--text-primary)}
header{justify-content:space-between;flex-wrap:wrap;min-height:72px;padding:12px clamp(16px,4vw,64px);border-bottom:1px solid var(--line);font-weight:600}
fieldset{padding:0;border:0}
label,button,summary{cursor:pointer;min-height:32px}
.switch{display:flex;flex-wrap:wrap;gap:2px;background:var(--surface-sunken);border:1px solid var(--border-strong);border-radius:var(--radius-md);padding:3px;width:fit-content}
.switch label{border-radius:var(--radius-sm);padding:4px 12px;color:var(--text-secondary);font-weight:600}
.switch label:hover{background:var(--surface-2)}
.switch label:has(:checked),button{background:var(--accent);color:var(--text-on-accent)}
.switch label:has(:checked){text-decoration:underline;text-underline-offset:4px}
main{width:min(100%,1220px);margin:auto;padding:clamp(24px,3vw,48px) clamp(16px,4vw,64px) 56px}
section{scroll-margin-top:160px}
section:not(#overview):not(:target),main:has(section:not(#overview):target) #overview{display:none}
.intro{font-size:1rem;margin:10px 0 28px}
.demo,.previews a,.box,details,.icons>div{border:1px solid var(--line);border-radius:var(--radius-md)}
.context{flex-wrap:wrap;gap:12px;padding:14px 20px;border-bottom:1px solid var(--line)}
.context h2 span,.headings,.hint{color:var(--text-secondary)}
.tag,.change,.flag{font-weight:600;gap:5px;width:fit-content}
.tag,.change{border-radius:2px;font-size:.8125rem;min-height:24px;padding:2px 6px}
.test{background:var(--env-test-bg);border:1px solid var(--env-test-border);color:var(--env-test-fg)}
.compact{margin-left:auto;color:var(--text-secondary)}
input[type=checkbox]{accent-color:var(--accent);width:16px;height:16px;margin:0;flex-shrink:0}
.review{display:grid;grid-template-columns:1.65fr 1fr}
.rows{padding-block:12px}
.row{display:grid;grid-template-columns:1.45fr 1fr 1.1fr;gap:12px;align-items:center;padding:4px 18px;border-left:4px solid transparent;min-height:var(--size-row-comfortable);border-bottom:1px solid var(--border-subtle)}
.row>:nth-last-child(2){text-align:right}
.row>:last-child{justify-self:end}
.row:has(:checked){background:var(--selection-row-bg);border-left-color:var(--selection-row-mark)}
.row:has(input:focus-visible){outline-offset:-3px}
.row:hover:not(:has(:checked)):not(.headings){border-left-color:var(--row-hover-mark)}
.demo:has(#compact:checked) .row:not(.headings){min-height:var(--size-row-compact);padding-block:1px}
.equal .change{color:var(--text-secondary);font-weight:400}
.minor .change{color:var(--deviation-minor-fg);background:var(--deviation-minor-bg);border:1px solid var(--deviation-minor-border)}
.major .change{color:var(--deviation-major-badge-fg);background:var(--deviation-major-badge-bg)}
.missing .change{background:var(--no-reference-bg);border:1px dashed var(--no-reference-border);color:var(--no-reference-fg)}
.correct .change{justify-self:end;color:var(--confidence-correct-fg);border:2px solid var(--confidence-correct-border);background:var(--surface-sunken)}
.hint,.note{margin:16px 0 0}.hint{padding:0 20px}
.details{padding:24px;background:var(--surface-2);border-left:1px solid var(--line);box-shadow:inset 0 2px var(--border-frame-accent)}
.detail,.accepted{display:none}
.detail h3{margin:8px 0 16px;font-size:1.375rem}
.flag{color:var(--text-secondary)}
.major .flag{color:var(--deviation-major-fg)}
.minor .flag{color:var(--deviation-minor-fg)}
.correct .flag{color:var(--confidence-correct-fg)}
dl{display:flex;gap:12px;justify-content:space-between;flex-wrap:wrap}
dt{font-size:.8125rem;color:var(--text-secondary)}
dd{font-size:1.125rem;font-weight:700;margin:4px 0}
.detail p,.confirm{margin-top:16px}
.confirm{font-weight:600}
.detail:has(#confirm:checked) .accepted{display:block;color:var(--success-fg)}
.below{margin:32px 0 16px}
.previews,.palette,.icons{display:grid;gap:16px}
.previews{grid-template-columns:repeat(3,minmax(0,1fr))}
.previews a{padding:16px 20px;color:var(--text-primary)}
.previews a>span{float:right;color:var(--text-link)}
.previews a>div{margin-bottom:16px;min-height:44px;display:flex;align-items:center;gap:10px}
.swatches span{width:36px;aspect-ratio:1;border-radius:var(--radius-sm)}
.swatches span:nth-child(1){background:var(--accent)}
.swatches span:nth-child(2){background:var(--success-fg)}
.swatches span:nth-child(3){background:var(--deviation-minor-fg)}
.swatches span:nth-child(4){background:var(--deviation-major-fg)}
.swatches span:nth-child(5){background:var(--critical-fg)}
.letters{font-size:2rem;font-weight:700}.letters b{font-size:1.25rem;color:var(--text-secondary)}
.samples svg{color:var(--text-link)}
.palette{grid-template-columns:repeat(auto-fit,minmax(min(158px,100%),1fr))}
.colour{font-size:.8125rem}.colour>div{height:64px;border:1px solid var(--border-strong);border-radius:var(--radius-md);margin-bottom:8px}
.hex{display:none}
body:has(#dark:checked) .hex.dark,body:has(#light:checked) .hex.light,body:has(#high-contrast:checked) .hex.high-contrast{display:block}
@media(prefers-color-scheme:light){body:has(#system:checked) .hex.light{display:block}}
@media(prefers-color-scheme:dark){body:has(#system:checked) .hex.dark{display:block}}
.specimen,.entry,.measure{display:grid;grid-template-columns:1fr 2fr;align-items:center;gap:16px;border-top:1px solid var(--line);padding:16px 0}
.measure{grid-template-columns:minmax(9rem,1fr) 4rem 2fr;padding:8px 0}
.measure span:last-child{display:block;max-width:100%;height:14px;background:var(--accent)}
.measure .radius{padding:12px;width:52px}
.icons{margin-top:16px;grid-template-columns:repeat(auto-fill,minmax(min(136px,100%),1fr))}
.icons>div{text-align:center;background:var(--surface-1);padding:18px 8px}
.icons>div>div{display:flex;align-items:center;justify-content:center;gap:12px;margin-bottom:12px}
details{margin-top:8px}summary{padding:14px 16px}summary span{color:var(--text-secondary)}
.entry{margin:0 16px;align-items:start}.entry strong{margin-bottom:8px}.entry svg{color:var(--cue)}
.entry p{margin-bottom:6px}
.box{padding:24px}
.elevation{margin-block:24px;text-align:center}
.scale .switch{margin-block:16px}
.sample{display:flex;flex-wrap:wrap;align-items:center;gap:1em;padding:1em;background:var(--surface-sunken);font-size:var(--sample-size)}
.language-sample{margin-top:24px}
.language-sample [aria-live] div{padding:1em;font-size:var(--sample-size);background:var(--surface-sunken);line-height:1.55;overflow-wrap:anywhere}
.language-sample [aria-live] p{font-size:inherit;margin:0.35em 0 0}
.language-sample:has(#lang-en:checked) div[lang="de-DE"],.language-sample:has(#lang-de:checked) div[lang="en-GB"]{display:none}
.sample b{font-family:var(--mono)}
.sample label{min-height:2.3em}
.sample input{font-size:inherit;width:1em;height:1em}
.box p,.message,li,form{margin-top:12px}
button,input[type=text]{min-height:36px;font:600 .875rem var(--sans);border-radius:var(--radius-sm);padding:6px 12px}
input[type=text]{font-family:var(--mono);text-align:right;max-width:100%;background:var(--surface-sunken);color:var(--text-primary);border:1px solid var(--border-strong)}
form small{display:block;margin:4px 0 16px}
form .switch{margin:8px 0}
form legend{color:var(--text-primary);background:var(--surface-1);padding:0 6px}
button{border:0;margin-top:12px}button:hover{background:var(--accent-hover)}button:active{background:var(--accent-pressed)}
.message{background:var(--fill);color:var(--ink);border:1px solid var(--line);padding:12px 16px}
.message strong{margin-bottom:4px}
#checks p+p{margin-top:12px}
@media(max-width:1120px){
  .review{grid-template-columns:1fr}
  .details{border-left:0;padding:16px 20px}
  dl{justify-content:start;gap:24px}
}
@media(max-width:920px){
  .shell{display:block}
  nav{position:static;height:auto;display:flex;flex-wrap:wrap;gap:4px;padding:8px 16px;border:0}
  .brand{margin:0 12px 0 0}
  nav a{min-height:32px;padding:6px 8px;gap:6px}
  .eyebrow,nav a svg{display:none}
  header{min-height:0;padding:8px 16px 12px}
  section{scroll-margin-top:240px}
}
@media(max-width:650px){
  header>span,.hint,.headings{display:none}
  .row{grid-template-columns:1fr 1fr;gap:6px;padding:10px 12px}
  .row strong{grid-column:1/-1}
  .row>:nth-last-child(2){text-align:left;justify-self:start}
  .entry,.specimen,.previews{grid-template-columns:1fr}
  .switch label{padding:4px 8px}
  .compact{margin-left:0}
  .measure{grid-template-columns:1fr 4rem}
  .measure span:last-child{grid-column:1/-1}
  .previews a>div{margin-bottom:8px}
  .demo:has(#compact:checked) .row:not(.headings){padding-block:6px}
}
@media(forced-colors:active){
  .switch label:has(:checked),.row:has(:checked){border:2px solid Highlight}
  :focus-visible,label:has(input:focus-visible){outline:2px solid Highlight}
}
"#;
