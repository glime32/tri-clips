$dossier = Split-Path -Parent $MyInvocation.MyCommand.Definition
Install-ChocolateyZipPackage -PackageName 'tri-clips' -UnzipLocation $dossier `
  -Url64bit 'https://github.com/glime32/tri-clips/releases/download/v0.2.0/tri-clips-0.2.0-windows-x86_64.zip' `
  -Checksum64 '@SHA256@' -ChecksumType64 'sha256'
