param(
 [Parameter(Mandatory=$true)][string]$Sdk,
 [Parameter(Mandatory=$true)][string]$Keystore,
 [Parameter(Mandatory=$true)][string]$PasswordFile
)
$ErrorActionPreference="Stop"
$bt=(Resolve-Path "$Sdk/build-tools/34.0.0").Path
$jar=(Resolve-Path "$Sdk/platforms/android-34/android.jar").Path
$Keystore=(Resolve-Path $Keystore).Path
$PasswordFile=(Resolve-Path $PasswordFile).Path
$project=(Resolve-Path "$PSScriptRoot/..").Path
$apk="$project/MemePocket-v0.6.0-android.apk"
$temp=New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid()))
Push-Location $temp.FullName
try {
New-Item -ItemType Directory -Force -Path apk/classes,apk/res/drawable,apk/dex|Out-Null
Copy-Item "$project/src-tauri/icons/icon.png" apk/res/drawable/pocket.png
& "$bt/aapt.exe" package -f -M "$project/mobile/AndroidManifest.xml" -I $jar -S apk/res -F apk/base.apk
if($LASTEXITCODE){throw "Android build failed"}
javac -encoding UTF-8 --release 8 -classpath $jar -d apk/classes (Get-ChildItem "$project/mobile/*.java").FullName
if($LASTEXITCODE){throw "Android build failed"}
jar cf apk/classes.jar -C apk/classes .
java -cp "$bt/lib/d8.jar" com.android.tools.r8.D8 --min-api 26 --lib $jar --output apk/dex apk/classes.jar
if($LASTEXITCODE){throw "Android build failed"}
jar uf apk/base.apk -C apk/dex classes.dex
& "$bt/zipalign.exe" -f 4 apk/base.apk apk/aligned.apk
if($LASTEXITCODE){throw "Android build failed"}
java -jar "$bt/lib/apksigner.jar" sign --ks $Keystore --ks-pass "file:$PasswordFile" --v4-signing-enabled false --out $apk apk/aligned.apk
if($LASTEXITCODE){throw "Android build failed"}
java -jar "$bt/lib/apksigner.jar" verify -v $apk
if($LASTEXITCODE){throw "Signature verification failed"}
& "$bt/aapt.exe" dump badging $apk|Select-Object -First 7
} finally {Pop-Location}
