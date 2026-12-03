# 技術検証の結果

作り始めるときに、Tauri と Windows の Shell API で実現できるかを確かめた項目の記録。手動で確かめる項目の今の状態は [checklist.md](checklist.md) にある。

| # | 項目 | 自動テスト | 画面での確認 |
|---|---|---|---|
| 1 | 右クリックメニュー | ファイルのメニューに delete / rename / properties がある。フォルダの背景メニューが作れる（`context_menu.rs`） | クリックした位置に Explorer と同じメニューが出る。「送る」「新規作成」のサブメニューも動く |
| 2 | Explorer へのドラッグ | ドラッグ用のデータに CF_HDROP と全パスが入る（`dragdrop.rs`） | Explorer へドロップして移動 / コピーできる |
| 3 | Explorer からのドロップ | — | 落とした位置のフォルダ、ペイン、タブへコピー / 移動できる |
| 4 | 1万件の列挙 | release ビルドで 11.5ms（目標 300ms） | 1000 件を超えるフォルダを含む 8 ペインがすぐに表示される |
| 5 | アイコンと縮小版 | `.txt` とフォルダのアイコンが PNG で返る。同じ拡張子はキャッシュを使う（`icons.rs`） | 画像ファイルの縮小版が出る |
| 6 | ファイル操作と元に戻す | コピー、移動、名前変更、新規作成（名前の重複）、複製、ショートカット、ごみ箱へ送る、のそれぞれを元に戻せる（`fileops/`） | 進捗と確認は Windows 標準のダイアログが出る |
| 7 | 仮想フォルダ | PC、ごみ箱、ネットワーク、デスクトップ（名前空間のルート）を列挙できる | `\\サーバー名` で共有フォルダの一覧が出る |

## 公開前に確かめたこと（2026-11-16）

- **衝突したときに進捗シンクへ届くもの**：同じ名前がある先へコピーして上書き・統合すると、`PostCopyItem` は上書き先・統合先の既存の項目を `S_OK` で返す。フォルダは、フォルダ自身に続けて中の項目も 1 件ずつ届く。同じドライブでの移動は `COPYENGINE_S_DONT_PROCESS_CHILDREN`（0x270008）、統合したフォルダは `COPYENGINE_S_NOT_HANDLED`（0x270003）。どれも成功コードなので、結果コードでは「新しく作られた項目」と見分けられない。そこで、操作の前に落とす先に同じ名前があった項目は、元に戻す記録から外す（`fileops/mod.rs` の `names_taken`）。中の項目は、親が記録に入るので外す（`is_inside`）
- **フォルダの監視が止まるとき**：notify（`ReadDirectoryChangesW`）は、監視中のフォルダが消えたり共有が切れたりすると、何も知らせずにそのフォルダの監視をやめる。そこで 3 秒ごとにフォルダがあるかを確かめ、戻ったら張り直す（`watcher.rs` の `check_alive`）
- **オンラインのみのファイル**：Dropbox の「オンラインのみ」の画像で、`IShellItemImageFactory::GetImage` のアイコン（`SIIGBF_ICONONLY`）と縮小版（256px）を取った。どちらも画像が返り、ファイルは「オンラインのみ」のままだった（`FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` が付いたまま）。再現：ファイルのパスを書いたテキストファイルを `VESTA_TEST_ONLINE_ONLY` に指定して `cargo test online_only_file_stays -- --ignored --nocapture`。OneDrive では確かめていない
- **260 文字を超えるパス**（327 文字のフォルダ。`cargo test long_paths_probe -- --ignored --nocapture`）：一覧、コピー、名前の変更とその取り消しはできた。シェルは作った項目のパスを短い名前（`とても~1`）で返す。ごみ箱へ送る操作は「指定されたファイルが見つかりません」で失敗し、新規作成は中止になった。マニフェストの `longPathAware` は付けていない
- **並び順**：`Intl.Collator("ja", { numeric: true })` は、全角の数字も数として比べる

## Explorer のタブを閉じる（2026-12-03、Windows 11）

`Explorer.Import` のために、Explorer のタブを 1 つずつ閉じる方法を試した。

- `IShellWindows` は、Explorer のタブを 1 つずつ別の項目として返す。同じウィンドウのタブは `IWebBrowser2::HWND` が同じ（ウィンドウ `CabinetWClass` のハンドル）。各タブの場所は `IShellBrowser::QueryActiveShellView` → `IFolderView::GetFolder(IPersistFolder2)` → `GetCurFolder` で取れる（ホームも `::{F874310E-...}` として取れる）
- `IWebBrowser2::Quit`：成功を返すが、タブもウィンドウも閉じない
- タブごとの子ウィンドウ（`ShellTabWindowClass`。`IShellBrowser::GetWindow` で取れる）に `WM_CLOSE`：何も起きない
- `Navigate2` の `navOpenInNewTab`（0x800）：新しいタブにならず、その場で移動する
- **UI Automation**：ウィンドウの中のタブ（`TabItem`、クラス `ListViewItem`）の子に「タブを閉じる」ボタン（`AutomationId=CloseButton`）があり、`Invoke` でそのタブだけが閉じる。ホームの「最近使用した項目」なども `TabItem` だが、このボタンが無いので見分けられる
- ウィンドウのタブを全部閉じるなら、ウィンドウに `WM_CLOSE` で閉じる（Avesta と同じ）
- 採用：全部ならウィンドウに `WM_CLOSE`、一部なら UI Automation でボタンを押す。UI Automation のタブと `IShellWindows` の項目を結ぶのは名前（`IWebBrowser2::LocationName`）だけなので、残すタブと同じ名前のタブは閉じない（`src-tauri/src/explorer.rs`）

## 当初の想定から変えたこと

- **外へのドラッグ**：`drag` crate はやめた。効果をコピーか移動の一方しか指定できず、古い `windows` 0.58 も一緒に入るため。代わりに `SHDoDragDrop` で COPY | MOVE | LINK を渡し、ドロップ先に決めさせる。
- **ごみ箱から元に戻す**：IFileOperation の PostDeleteItem で受け取る項目は、ごみ箱の中の `$R...` ファイルそのもので、その右クリックメニューに「元に戻す」がない。そこで `$R...` のパスを記録しておき、元に戻すときにごみ箱を列挙して一致する項目を探し、その「元に戻す」（undelete）を実行する。見つからなければ、`$R...` ファイルを元のパスへ移す（元の場所に同じ名前の項目があれば、上書きせずに止める）。
- **ビルド出力**：リポジトリを Dropbox などの同期フォルダに置くと、`target/` を同期しようとしてビルドが失敗する。`src-tauri/.cargo/config.toml`（git 管理外）で出力先を同期の外にする（`docs/development.md`）。
