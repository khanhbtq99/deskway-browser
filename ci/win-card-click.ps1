# Chỉ dùng trong SELFTEST: đo đúng nút (kể cả ở popup dw-perm), sau đó bấm chuột thật.
# Không gọi .click() hoặc tự gửi command giữ/bỏ file/lưu mật khẩu thay cho nút thật.
# Cmd/Probe do win-ui hoặc win-safety cung cấp. Toạ độ CEF tính theo DIP.
function Get-DwCardButtonPoint([string]$selector) {
  Cmd 'ui:if(typeof POPS!=="undefined")send({cmd:"test_note",key:"cardPoint",value:""})'
  $q = ConvertTo-Json $selector -Compress
  Cmd ('ui:(()=>{if(typeof POPS==="undefined")return;const sel=' + $q + ';const b=$(sel);const box=$("#cards");window.__dwCardTestHit=false;if(window.__dwCardTestListener&&box)box.removeEventListener("click",window.__dwCardTestListener,true);const f=e=>{if(e.isTrusted&&e.target.closest(sel))window.__dwCardTestHit=true};window.__dwCardTestListener=f;if(box)box.addEventListener("click",f,true);const r=b?.getBoundingClientRect();const x=r?r.x+r.width/2:0,y=r?r.y+r.height/2:0;const pop=b?(Object.keys(POPS).find(k=>POPS[k].doc===b.ownerDocument)||""):"";const hit=b?.ownerDocument.elementFromPoint(x,y);send({cmd:"test_note",key:"cardPoint",value:JSON.stringify({found:!!b,enabled:!!b&&!b.disabled,hit:!!hit&&!!b&&(hit===b||b.contains(hit)),connected:!!b?.isConnected,pop,x,y,dpr:b?.ownerDocument.defaultView.devicePixelRatio||1})})})()')
  $st = Probe
  if (-not $st.test_notes.cardPoint) { Write-Host "THẺ: không nhận toạ độ nút"; return $null }
  $a = $st.test_notes.cardPoint | ConvertFrom-Json
  Write-Host "THẺ: $($st.test_notes.cardPoint)"
  if (-not ($a.found -and $a.enabled -and $a.hit -and $a.connected)) { return $null }
  if ($a.pop) {
    $p = $st.pops | Where-Object { $_.name -eq $a.pop } | Select-Object -First 1
    if (-not ($p.visible -and $p.screen)) { Write-Host "THẺ: popup chưa hiện"; return $null }
    $rect = $p.screen
  } else {
    $rect = $st.sidebar_screen
  }
  if (-not $rect -or $a.x -lt 0 -or $a.y -lt 0 -or $a.x -ge $rect[2] -or $a.y -ge $rect[3]) {
    Write-Host "THẺ: nút nằm ngoài khung thật $($rect -join ',')"; return $null
  }
  , @([int](($rect[0]+$a.x)*$a.dpr),[int](($rect[1]+$a.y)*$a.dpr))
}
function Test-DwCardButtonHit {
  Cmd 'ui:(()=>{if(typeof POPS==="undefined")return;send({cmd:"test_note",key:"cardHit",value:String(!!window.__dwCardTestHit)});const box=$("#cards");if(window.__dwCardTestListener&&box)box.removeEventListener("click",window.__dwCardTestListener,true);window.__dwCardTestListener=null})()'
  $st = Probe
  Write-Host "THẺ: sự kiện chuột thật = $($st.test_notes.cardHit)"
  return ($st.test_notes.cardHit -eq "true")
}
