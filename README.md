# xiaomi-ai-key

Xiaomi のノート PC についている、使い道のない「AI キー」を **Claude デスクトップ呼び出しキー**（または好きなアプリの呼び出しキー）にする、Windows 用の小さな常駐ツールです。

- キーを押すと Claude が前面に出る。起動していなければ起動する
- Claude が前面にあるときに押すと最小化して、直前に使っていたウィンドウに戻る（トグル）
- Rust 製、外部クレート無し。exe は約 220KB、常駐メモリは Private で約 1MB
- 設定ファイルで、拾うキーや起動するアプリを変えられる

> English summary: A tiny Windows background tool (Rust, no dependencies, ~1 MB private memory) that turns the otherwise dead "AI key" on Xiaomi laptops into a hotkey that brings Claude Desktop (or any app you configure) to the front, and minimizes it again on the next press.

## 動作確認済み

| 機種 | AI キーが送るコード |
|---|---|
| Xiaomi Book Pro 14 2022 (TM2119) | `vk=0x16` / `scan=0xF2`（押下 1 回で keydown が 2 回来る、keyup 無し） |

他の機種でも、キーが普通のキーボード入力として届いていれば、設定で `vk` / `scan` を合わせれば動くはずです（下の「自分の機種のキーコードを調べる」を参照）。

## インストール

1. [Releases](https://github.com/tainakanchu/xiaomi-ai-key/releases/latest) から `xiaomi-ai-key-vX.Y.Z-x86_64-windows.zip` をダウンロードして展開する（`.sha256` でハッシュを確認できます）

   自分でビルドする場合は [Rust](https://rustup.rs/) を入れて `cargo build --release`（`target\release\xiaomi-ai-key.exe` ができます）

2. 好きな場所に置く（例）

   ```powershell
   New-Item -ItemType Directory -Force "$env:LOCALAPPDATA\Programs\xiaomi-ai-key"
   Copy-Item xiaomi-ai-key.exe "$env:LOCALAPPDATA\Programs\xiaomi-ai-key\"
   ```

   Windows SmartScreen に「認識されないアプリ」と出た場合は、署名していないためです。「詳細情報」→「実行」で起動できます。

3. ログオン時に自動起動させる

   ```powershell
   reg add HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v XiaomiAiKey /t REG_SZ /d "\"$env:LOCALAPPDATA\Programs\xiaomi-ai-key\xiaomi-ai-key.exe\"" /f
   ```

4. 今すぐ起動する（ウィンドウは出ません）

   ```powershell
   & "$env:LOCALAPPDATA\Programs\xiaomi-ai-key\xiaomi-ai-key.exe"
   ```

二重起動はしないので、何回起動しても常駐するのは 1 つだけです。

## 設定

`xiaomi-ai-key.exe` と同じフォルダに `config.ini` を置くと読み込みます。無ければ Claude デスクトップ向けのデフォルトで動きます。書き方は [config.example.ini](config.example.ini) を見てください。

| キー | 意味 | デフォルト |
|---|---|---|
| `vk` | 拾う仮想キーコード | `0x16` |
| `scan` | 拾うスキャンコード（`0` なら `vk` だけで判定） | `0xF2` |
| `exe` | 呼び出すアプリ（`%環境変数%` が使える） | `%LOCALAPPDATA%\AnthropicClaude\claude.exe` |
| `match_dir` | このフォルダ以下の、`exe` と同じファイル名の実行ファイルのウィンドウを対象にする | `exe` のあるフォルダ |
| `debounce_ms` | この時間以内の連続入力は 1 回として扱う | `400` |
| `toggle` | 対象が前面のときに押したら最小化するか | `true` |

書き間違いがあると、起動時にメッセージボックスで警告を出し、その項目はデフォルト値で動きます。設定を変えたら常駐プロセスを再起動してください。

## 自分の機種のキーコードを調べる

[tools/keyspy.ps1](tools/keyspy.ps1) を実行して、指定した秒数のあいだに調べたいキーを押すと、届いたキーコードが表示されます。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\keyspy.ps1 30
```

`LLKB ... vk=0x?? ... sc=0x??` の行が出れば、その値を `config.ini` の `vk` / `scan` に書けば使えます。何も出ない場合は、キーがメーカー独自のドライバ経由（ACPI/WMI など）でしか届いておらず、このツールでは拾えません。

## アンインストール

```powershell
taskkill /IM xiaomi-ai-key.exe /F
reg delete HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v XiaomiAiKey /f
Remove-Item -Recurse "$env:LOCALAPPDATA\Programs\xiaomi-ai-key"
```

## 仕組みと制限

- 低レベルキーボードフック（`WH_KEYBOARD_LL`）で対象キーだけを横取りし、元のキーとしては流しません（AI キーの場合は IME に届かなくなります）
- 管理者権限で動いているウィンドウが前面にあるときは、Windows の仕様でキーを拾えません
- 対象アプリのウィンドウが見つからない（未起動、トレイに格納中など）ときは `exe` を起動します。Claude デスクトップのような Electron アプリなら、起動済みでも既存のウィンドウが前に出ます

## 免責

非公式のツールです。Xiaomi、Anthropic とは一切関係ありません。"Xiaomi"、"Claude" は各社の商標で、ここでは対応機種や起動対象を説明するためだけに使っています。

## リリースの作り方（メンテナ向け）

`Cargo.toml` の `version` を上げてコミットし、同じバージョンのタグを push すると、GitHub Actions が exe をビルドして Release を作ります。

```powershell
git tag v0.1.0
git push origin v0.1.0
```

## License

[MIT](LICENSE)
