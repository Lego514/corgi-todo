# Corgi To-Do

A Windows desktop planner with recurring tasks, a corgi focus timer, and optional LeetCoach practice lists. Switch between English and Traditional Chinese anytime.

[Download the Windows x64 preview](https://github.com/Lego514/corgi-todo/releases/download/v0.1.0-preview.1/CorgiTodo-Windows-x64-preview.zip) · [Release notes and SHA-256](https://github.com/Lego514/corgi-todo/releases/tag/v0.1.0-preview.1)

## Get started

1. Extract the whole ZIP and open **CorgiTodo.exe**. Leave the **runtime** folder beside it. The preview is unsigned and includes Node.js.
2. Choose a date and select **Add a task**. Pick Once, Daily, Weekdays or Custom. An optional time sets the order. It does not trigger a reminder.
3. Check off each task for the selected date. Edit a recurring task under **All tasks**. The clock button opens 25- and 50-minute focus sessions.

## Optional LeetCoach connection

Use **LeetCoach → Connect Coach**. Create a key on your [Coach account page](https://coach.legoli.dev/#/account) with `today:read`. Add `attempts:read` for history. Paste the key into the masked field and select **Verify and save**.

Coach requests are read-only. Checking a local task does not record practice. You can remove the local key and practice cache under **Manage key**. To revoke the key, use your Coach account.

Tasks and preferences are plain JSON in `%LOCALAPPDATA%\CorgiTodo`. Close the app before backing up `tasks-v1.json`. The Coach cache is encrypted separately and the key is kept in Windows Credential Manager. People sharing a PC should use separate Windows accounts. Switching Coach accounts does not switch task lists.

## 繁體中文

完整解壓縮後開啟 **CorgiTodo.exe**，保留旁邊的 **runtime** 資料夾。按右上角「中」切換繁體中文。這是尚未簽署的 Windows x64 預覽版。

在「今天」選擇日期並新增單次、每天、平日或自訂星期的任務。每天分開記錄勾選狀態。右上角的柯基時鐘可以啟動專注計時。

可選擇在 LeetCoach 分頁連接自己的帳號，查看每日複習、新題和練習紀錄。任務只存於本機，不會上傳給 Coach。多人共用電腦時，請各自登入 Windows。

## Build on Windows x64

Use Rust with rustup and the toolchain in `rust-toolchain.toml`. Run these commands from the repository root in PowerShell.

```powershell
cargo test --locked -- --skip isolated_windows_credential_round_trip
cargo build --locked --release
$dest = 'target/x86_64-pc-windows-gnullvm/release/runtime'
New-Item -ItemType Directory -Force -Path $dest
Copy-Item runtime/*.ts,runtime/package.json -Destination $dest
Copy-Item (Get-Command node.exe).Source -Destination $dest
```

Use Node.js 24 for the optional reader. Launch `target/x86_64-pc-windows-gnullvm/release/CorgiTodo.exe`. The skipped Windows integration test creates and removes a temporary test credential. Dependency notices are in [notices](notices/).
