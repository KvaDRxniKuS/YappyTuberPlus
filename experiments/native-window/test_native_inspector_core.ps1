# Run the feature-gated native core separately from the legacy default core.
$output = & cargo test -p rig-core --features native-inspector-extensions --target x86_64-pc-windows-msvc 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {
  $failureStart=$output.IndexOf('failures:')
  if ($failureStart -ge 0) {$tail=$output.Substring($failureStart)} else {$tail=$output.Substring([Math]::Max(0,$output.Length-3000))}
  if ($tail.Length -gt 3000) {$tail=$tail.Substring(0,3000)}
  Write-Output ('::error title=Native inspector core tests::'+$tail.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'))
  throw 'native inspector core tests failed'
}
