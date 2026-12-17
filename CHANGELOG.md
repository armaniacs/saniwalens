# Changelog

このプロジェクトの主な変更を記録する。記録対象はオリジナル
（[`lambdalisue/cclens`](https://github.com/lambdalisue/cclens) `v0.4.0`）
からの差分のみとする。オリジナル側の変更履歴は含めない。

形式は [Keep a Changelog](https://keepachangelog.com/ja/1.1.0/) に従い、
バージョンは [Semantic Versioning](https://semver.org/lang/ja/) に従う。
各節はタグ間差分単位で記録する（ブランチ差分単位ではない）。

## [0.6.11] - 2026-12-17

### Removed

- Web UI（`saniwalens web`）を撤去する（PBI 17、廃止ラウンド終末）。
  `web` サブコマンド・`src/web/` 全体と Web 資産・Web 由来 e2e と
  `web-check`・`just` の web/e2e 系レシピ・Playwright CI ワークフローを
  削除し、`docs/specs/web.md` は `docs/specs/archived/web.md` へ移動する。
  以降の開発は CLI とネイティブ GUI（`saniwalens-gui`）に集約する。
  両者が使う共有部（apply/rollback トランザクション・window/query 解析・
  config 読込・SQL 上限）は `cli/`・`store` へ移設し存続する。詳細は
  `docs/specs/2026-12-05-web-removal-design.md` を参照。

### Added

- Tauri ネイティブ GUI（`saniwalens-gui`）: CLI と同じストア・
  同じ型付きペイロードを読むデスクトップアプリ。doctor / waste / inventory /
  usage の 4 ビュー、進捗イベント付きの analyze、en/ja 切り替えを、ソケットを
  開かないネイティブウィンドウで提供する。バックエンドはライブラリの薄い IPC
  層（`spawn_blocking` + `saniwalens://progress`）、フロントエンドはゼロビルド
  （`gui/dist/`）。ja 文言は CP932 ゲートの `gui` ファミリ（下限 93）が検査する。
  リリースには macOS の `.app`（ditto で zip 化）と Windows のフレンドリー名
  exe zip を同一リリースへ添付し、`SHA256SUMS.txt` と build provenance の対象
  にする。crates.io publish と Homebrew tap は CLI 専用のまま無変更。
- `config` CLI（設定の読取・書込サブコマンド）と `export` CLI（redacted バンドルの共有）。
- Tauri GUI の SQL Explorer パネル（読取専用クエリ。`saniwalens sql` と同一 bounds）。
- `optimize --apply` の監査証跡：適用判断（`y`/`n`/`q`）を1行1JSONで
  `apply-audit.jsonl` に追記する（backup-first 順序を保持、`cleanup` の削除
  対象外）。適用後は増分再 analyze＋trend 差分の検証サマリを表示し、検証
  失敗でも適用は維持する。
- `export` バンドルの安定契約（`meta.version: 1`）：フィールド一覧と
  redact 方針を `docs/specs/cli.md`・`storage.md` に固定し、破壊的変更は
  version bump、未知フィールド無視の前方互換と新版拒否を実装する。
  GUI の保存も同一 builder を使う。
- `doctor` レポートの日英対応：言語解決順（`--language` > config >
  locale > 既定 en）を適用し、見出し・説明を日本語化する。数値・scope
  名・コマンド・JSONキー・stderr は不変で、英語既定出力はバイト同一。
- GUI の目録（inventory）ビューに列ソートと列フィルタを追加する。列見出し
  クリックで昇順/降順を切り替え（欠損値は常に末尾、同値は入力順を維持）、
  各列の下の入力欄で絞り込む。文字列列は大文字小文字を無視した部分一致、
  数値列は `>=100`・`>0`・`<5`・`=0`・裸の数値（一致）に対応。「X / Y 件を
  表示」と条件クリアボタンを表の上に置き、言語切替やウィンドウ変更の
  再描画をまたいでセッション中は条件を保持する。
- GUI の scope ピッカー：レールの scope 指定を手入力から `<select>` 化する。
  新 IPC `list_projects` と `Store::project_list`（`(project, root)`＋
  セッション数、busy 順）が候補を列挙し、全体 / Globalのみ /
  全プロジェクト / 各プロジェクト（件数付き）から選ぶ。`global` は
  PC全体の設定、`project:<project>` は作業した1つのフォルダ（opencode
  は起動 cwd、Claude Code は folded slug）を指す。ハーネス切替・言語切替
  （ラベルのみ）・解析実行後に候補を更新し、残存する選択は維持する。
- アドバイザ起動の解決フォールバック：Finder/Dock 起動の GUI は最小
  PATH しか継承しないため、bare binary が PATH に見えない場合に限り
  ユーザーの通常の場所（`~/.bun/bin`・mise shims・`~/.local/bin`・
  `/opt/homebrew/bin`・`/usr/local/bin`）を探索して絶対パスで起動する
  （`cli/headless.rs`）。PATH 優先は維持し、何も解決しなければ従来の
  "is it installed and on PATH?" のまま失敗する。
- アドバイザ不在時の GUI 案内：起動失敗の文言を検出して日本語の通知と
  CLI コマンドのコピー表示に振り分ける。ターミナル側は PATH が通って
  いるため、コピーした `saniwalens optimize --apply --scope ...` で最適化
  を実行できる。

### Fixed

- GUI の「プランを作る」が `opencode` 未検出（os error 2）で失敗する問題を、
  上記の起動解決フォールバックで修正する。`~/.bun/bin` 等のユーザー領域
  インストールが GUI からも見えるようになる。
- GUI のプラン作成が、アドバイザー完走後にもかかわらず `empty_plan`
  （読み取れる文章がない）で失敗する問題を修正する。原因は成功時の
  run log 削除：GUI 経路（`ProcessAdvisor::headless_with_progress`）が
  `keep_run_log()` を渡していたため、子プロセスの成功直後にログが消え、
  後続の `read_capped` が ENOENT になっていた。GUI 経路はログを保持して
  読み取り直後に自身で削除するよう変更（`keep_log: true`）。偽
  `opencode` による回帰テスト `tests/gui_plan_reads_kept_log.rs` を追加。
  欠落ログを空出力とみなす暫定回避は撤回する。
- GUI のプラン・プレビュー描画が `undefined is not an object (evaluating
  'plan.proposal_only.length')` で落ちる問題を修正する。Rust 側
  `OptimizePlanPayload` は camelCase（`planPath` / `proposalOnly` /
  `expectedSha256` / `afterText`）で直列化するのに、フロントが
  snake_case を読んでいた。フロントを camelCase に合わせ、smoke の
  フィクスチャと Rust の直列化フィールド名テストを追加。
- GUI の最適化プレビューが分かりにくく、何が変わるか見えないまま
  チェックを求めていた問題を改善する。適用可能な変更は1件ずつカード
  表示にし、チェックボックス・パス・追加/削除行数・折りたたみ式の
  色付き差分（`change.diff`、表示は先頭200行まで）を出す。冒頭と
  各セクションに説明文（チェックしたものだけ適用、確認ダイアログ、
  世代ごとのバックアップと「整理する」からの復元、提案のみは自動適用
  しない）を追加し、プラン生成直後はチェックを空にする。
- `core::optimize_apply::parse_plan` で同一パスへの変更ブロックを
  重複排除する。 advisor が同一ブロックを二重出力した場合（実測:
  2ファイルが4行に化けた）は完全一致の重複を1件に畳み、同一パスで
  内容が異なる2件目は自動適用せず提案のみ（理由: duplicate target）に
  隔離して、apply の `DuplicateTarget` 拒否で行き止まりになるのを防ぐ。
- GUI の右側ステージ（最適化パネル等）に縦スクロールが無く、差分を
  開くと下の内容が読めなかった問題を修正する。`.stage > .panel` を
  残り高さに縮めて内部スクロール（`overflow-y: auto`）できるようにする。
  左レールは従来通りスクロールする。
- アドバイザーが正常完了して「変更不要」と答えた場合（変更ブロックなしの
  文章のみ）に、GUI が `plan_format` 失敗として「失敗」表示にしていた
  のを修正する。読み取れる文章がある空プランを正当な結果として扱い、
  プランファイルは保存しつつプレビューに「変更の提案はありませんでした」
  と理由の参照先を表示する（進捗も「完了」になる）。回帰テストを
  `tests/gui_plan_reads_kept_log.rs` に追加。
- アドバイザー実行の出力予算超過（`RUN_OUTPUT_BUDGET`）でプラン作成が
  失敗する問題を修正する。予算を 4×`PLAN_MAX_BYTES`（256 KiB）から
  16×（1 MiB）へ引き上げ、実測の正当な実行（266172 バイトのツール雑音）
  を収める。真の暴走出力に対する歯止めは維持する。
- GUI の長時間実行の無反応感を解消する。進捗パネルに CSS スピナーと
  経過秒カウンタを追加し、analyze / plan / apply / sweep / rollback の
  全フローで点灯させる。アドバイザー実行中は `Advisor` tally をプラン
  ボタンのラベル（`プラン作成中... N`）に刻み、固まった表示にしない。
  ファイル名は進捗イベントに載せない（counts-only 契約を維持）。
- `make install-gui` / `scripts/build-macos-app.sh` が cargo の
  target-dir を決め打ち（`target/release/`）していた問題を修正する。
  ユーザー設定の `build.target-dir` や `CARGO_TARGET_DIR` で成果物が
  別ディレクトリに出る環境では `cp: No such file or directory` で失敗
  していたため、`cargo metadata` の `target_directory` を解決して使う。
  `make install` の `RELEASE_BIN` も同様に解決する。
- アドバイザーが非ゼロで終了した際、GUI が `advisor_failed: the advisor
  exited with exit status: 1` とだけ表示して原因が見えなかった問題を修正
  する。run log から `type: "error"` イベントの `message`（例:
  `This model is not available.`）を拾って失敗理由に添え、ログ自体は
  従来通り削除する（秘密保護）。
- アドバイザーの既定タイムアウト（`DEFAULT_BRIEFING_TIMEOUT`）を 5 分から
  15 分へ引き上げる。実測の 91 セッション / 8 プロジェクトのストアでは
  5 分で足りずタイムアウトしたため。CLI `--timeout` の既定値も同じ。
  GUI の最適化パネルに制限時間の入力欄（空欄=既定 15 分、`0`=無制限、
  `30s`/`2m` 等）を追加し、`run_optimize_plan` の `timeout` 引数から共有の
  `resolve_optimize_timeout`（CLI `--timeout` と同じ解釈）で処理する。
  あわせて `optimize-plan` の進捗は実行開始の1件だけログに残し、以降は
  プランボタンの件数表示へ集約する（失敗時も実行フェーズがログに残る）。
- GUI の最適化パネルにインライン進捗フィードを追加する（ボタン列の直下）。
  直近4行のステージを表示し、同一ステージの連続フレームは最終行を
  インプレース更新する。スピナーと経過秒を共有表示する。
  `.progress-live` / `.spinner` の CSS コメントが `//` になっていた
  誤りもあわせて修正する。

## [0.6.10] - 2026-12-04

### Added

- `saniwalens web`: ローカル対話型 Web ダッシュボードを追加。単一バイナリ・
  ビルド不要（Vanilla ES Modules + Inline SVG をバイナリ埋め込み）・
  外部 CDN ゼロ・完全オフライン。トークン認証（`X-Saniwalens-Token`）+
  Origin 検証。
  - Slice 1（MVP）: `doctor` / `overhead` / `waste` / `inventory` の
    4 ビューを CLI `--format json` と単一ソースの型付きペイロードで表示。
  - Slice 2: 残り 7 ビュー（`failures` / `stuck` / `trend` / `usage` /
    `models` / `sessions` / `prompts`）の図解、`sqlite_master` 参照付きの
    読み取り専用 SQL エクスプローラ（プリセット＋行数上限＋CSV/JSON 出力）、
    認証トークン非含有の単一 HTML スナップショット書き出し。
  - Slice 3: ブラウザからの `analyze` 実行（上限付き独立 SSE スレッドで
    進捗配信、ハーネス単位の二重起動排他・`--frozen` 拒否）、`config.toml`
    の GUI 編集（既存コメント・未知キー保持、原子書き込み、言語の
    ワンクリック既定保存）、`cleanup` の世代一覧・プレビュー付き整理。
  - Slice 4: 最適化ワークフロー（`core::optimize` ブリーフィング表示＋
    CLI 再現コマンドのコピー、Headless プラン生成の SSE 進捗、行単位
    Diff ビューアでの項目選択適用、適用前 SHA-256 照合・許可パス境界・
    `0600` バックアップ世代付きロールバック、`--frozen` 時の破壊操作拒否）。
  - web 最適化画面でブリーフィングのプレビューを編集し、編集済みテキストを
    そのまま headless プラン生成に渡せるようになった（directives と排他、
    その場限りのドラフト）。
- 開発者向け: `npm run web-check` が ja 文言の CP932 適合を自動検査する
  ゲートを追加（WHATWG index 由来の生成テーブルで、違反はキー名と
  文字付きで全件列挙）。あわせて ja 辞書の区切り文字（`·`→`・`）と
  波ダッシュ（`〜`→`～`）、ワークフロー完了印（`✓`→`完`）を
  CP932 適合へ寄せた。その後、検査対象を `i18n.js` 内の全 ja 表示文字列
  （辞書・用語集に加え `t` のフォールバック文言、経過時間ラベル、
  wedge / ロードモード / サーフェス種別 / フリクション提案の各ラベル
  マップ）へ広げ、文字列でない walk 対象は黙ってスキップせずシグナルに
  なり、違反を含むフィクスチャでゲートの失敗経路（キーと文字の列挙）を
  常設テストで pin した。さらに、import 不可のクラシックスクリプト
  `boot.js`（ja 表示文字列を `i18n.js` 経由にする配置規約の唯一の例外）
  の ja リテラルをソース抽出で検査対象に加えた。

### Changed

- GitHub Pages サイトを精密機器風のデザインに全面刷新。常時インクのベゼル
  （ヘッダー・マストヘッド・フッター）と磁器白の本文に、レンズアート由来の
  ローズ 1 色のアクセント。ホームをマストヘッド構成（大見出し、1 行リード、
  インストールワークベンチ、プライバシー注記、レンズアート）に再構成し、
  マストヘッド用レンズアート（`site/assets/lens.svg`）を追加。日本語ページの
  ヘッダーラベルもデスクトップ幅でインライン表示になるようヘッダー行を広げた。
- `saniwalens web` が開発中であることを案内に明記。`web --help` とトップレベル
  `Commands:` 一覧の文面に「In development: screens and options may change
  between releases.」を追記し、README（en/ja）のパイプライン表とサイトの
  docs ページの表にも `web` の行を追加。

### Fixed

- web 最適化画面の確認ダイアログをキーボードから操作できるようになった。
  `Escape` でキャンセル（外側クリックと同じ拒否パス）、`Tab` はダイアログ内の
  ボタン間のみを循環し、初期フォーカスは必ず安全側（キャンセル）ボタンに
  載る。確認を閉じると、それを出したトリガーボタンにフォーカスが戻る。
  あわせて、最適化タブから離脱すると出していた適用プレビューと確認は
  保持されなくなり（戻ってから再度クリックすれば出直る）、離脱後に
  到着した適用プレビューも画面に現れない。
- web 最適化画面: ブリーフィング編集中の再描画（再取得の完了や対象変更）でも
  textarea のフォーカスとキャレット位置が保持されるようになった。あわせて、
  空白のみのドラフトのプラン生成確認の文言に、本文が空になる旨が含まれる
  （判定自体はサーバ側のまま、クライアントでの送信拒否はしない）。
- サイトのナビがデスクトップ幅で非表示になるバグ。閉状態 popover 用の
  `opacity: 0` ルールが、popover 属性の除去後のインラインナビにも効いて
  いた。セレクタを閉状態 popover（`.site-menu[popover]`）にスコープして修正。

## [0.6.9] - 2026-11-22

### Added

- guide TUI の対話文面を advisor language に追従（`--language en` で英語の
  対話、`ja` は v0.6.8 までの文言バイト同一）。`cli/views/guide.rs` に
  `GuideText`（en/ja 語彙）を導入し、フローコードから言語分岐をなくした。
- opencode DB 読みをセッション単位ストリーミングに変更。`read_index`
  （data なし meta）+ `read_session_rows`（900 変数ずつの IN 分割で
  1 セッション分だけ data を読む）により、RSS が DB 全体比例から
  1 セッション分へ抑制される。fingerprint の message_count は
  data を含まない meta カウントになり、破損行を含む DB で stamp ペアが
  不一致になる潜在的再取り込みループを解消。

## [0.6.8] - 2026-11-22

### Fixed

- `analyze` が `~/.claude/projects` 不在の環境（新規ユーザー・fresh CI
  ランナー・nix sandbox）で `read projects dir` エラーになり、空セッション
  として成功しない問題を修正。不在を零セッションとして扱い、空ストアを
  作って成功する。v0.6.6 / v0.6.7 のリリースビルドがこの問題で失敗して
  いた — リリースビルドのテストが実ホストの `~/.claude` を実読みして
  いた非決定的依存（v0.6.6: `tests/advisor_language.rs` の seed、v0.6.7:
  `tests/apply_handoff.rs` の seed）を、合成 `CLAUDE_CONFIG_DIR` の
  hermetic 構成に変更済み。v0.6.7 は crates.io に publish されていない
  （Homebrew tap は v0.6.5 のまま）。

## [0.6.7] - 2026-11-22

### Fixed

- `tests/advisor_language.rs` の seed analyze が実ホストの `~/.claude/projects`
  を実読みしており、nix sandbox のように projects dir が不在な環境で
  リリースビルドが失敗する問題を修正。seed を空 fixture `projects` dir +
  `CLAUDE_CONFIG_DIR` の hermetic 構成に変更する。実コード（src/）への
  変更はなく、v0.6.6 のリリースビルドが crates.io / Homebrew tap まで
  到達しなかったことの補填。テストから発見した新規ユーザー環境での
  `analyze` 失敗（projects dir 不在時に Err）は台帳に PBI 候補として
  記録（本バージョンでは未修正）。

## [0.6.6] - 2026-11-22

### Added

- 性質ベーステスト（proptest）と熱経路ベンチ（criterion）を導入。
  analyze 100k 行・glob 照合・kilocode 窓帰属の 3 ベンチを常設する。

### Changed

- `optimize --frozen`（ガイド内の frozen 実行も同様）を本当に読み取り
  専用にした。ストアの作成・chmod・移行は行わず、不在ならエラー、既存
  なら経過時刻を表示する。
- `--timeout` を headless の全経路（`--verbose` 込み）に適用した。対話
  経路は期限を持たない旨を明示警告する。
- 破損・毒入り transcript への耐性を強化。不正 UTF-8 行はスキップして
  警告し、型不正の usage は 0 扱いで計数（行は消えない）、usage 数値は
  フィールドごとに 10^9 で飽和、時刻差分も飽和する。Claude 経路の
  analyzer version が 11 に上がるため、既存ストアは次回 open 時に
  再分析される。
- `waste` の never-fires 判定に照合予算を導入し、read-target 照会に
  上限（5,000）を設けた。予算が尽きた rule は名指しして警告する。
- 設計・実装整理（出力不変）。共有 row 型を core へ移管、ハーネス静的
  事実を `HarnessFacts` に集約、`session` の表示/解決を分離、`optimize`
  と `--apply` のプロローグを統一、範囲クエリの組立を集約。
- 引き続きの DRY/KISS 整理（出力不変）。`AgentCost` を core の単一定義
  に統一（store の briefing クエリが core の型を直接返す）、private
  ディレクトリ系プリミティブを store の 1 箇所に統一（警告の
  transport は各層が担う）、5,002 行だった `store.rs` を
  `store/{schema,migrate,briefing,permission,tests}` へ分割（`pub use`
  で `crate::store::` の経路は全て維持）。

### Fixed

- 端末出力の sanitize を完全化。生 C1（U+009B など 8-bit CSI）、
  bidi/ゼロ幅（U+2066-2069 含む）、CR を除去し、doctor の prose に
  transcript 由来の agent 名が素通ししていた経路を塞いだ。
- briefing の `by tool:` 行に transcript の tool 名が改行つきで流れ、
  指示注入できた経路を単行化で塞いだ。
- ガイドが手編集 config（行末コメント付きヘッダなど）に対してテーブル
  重複の不正 TOML を書き、次回起動が失敗する問題を修正。
- `--apply` の plan がログ打ち切りで尻切れでも marker 無しで保存される
  問題を修正。
- kilocode の請求窓帰属を二分探索化し、偏ったタスク（10 万件規模）で
  analyze が二次時間かかる問題を修正。
- private ディレクトリやストアが他人所有・group/world 書き込み可でも
  黙って使い続ける問題を修正（警告を出す）。
- ストア移行の version guard がトランザクション外で、異版並行時に
  素通りしうる問題を修正（guard を同一 tx 内へ、busy_timeout 5 秒）。
- ストア移行の収束対象が `subagent_runs` を列挙から漏らし、宣言への
  列追加時に既存ストアで INSERT が全滅しうる潜在問題を、未分類テーブル
  を移行時に失敗させるガードで封じた。

## [0.6.5] - 2026-11-20

### Added

- サイトヘッダに日英切替トグルを追加。テーマ切替の隣に常時表示し、
  ハンバーガー内にあった言語リンクはやめた。対訳ページへの素の
  リンク（JS 不要）で、英語のみの頁は日本語トップへ飛ばす。`head` に
  `rel=alternate` も付与する。

### Changed

- 依存クレート chrono をやめ、jiff へ置き換えた。chrono が
  RUSTSEC-2026-0543 で unmaintained 宣言され、`cargo deny` の依存ゲートが
  赤くなっていたため。RFC3339 表記・JST バケット境界・`--since` /
  `--last` の暦境界（±262,000年）・`cleanup` のローカル時刻表示は
  従来とバイト同一。

## [0.6.4] - 2026-11-17

### Added

- GitHub Pages サイト (`site/`)。導入・使い方・コマンド対応表・設計
  spec 全文・`--help` 生成の CLI リファレンスを日英で公開する。
  `main` への push で自動デプロイされる。

### Changed

- README / README.ja.md を導入から使い方の順に再構成した。リリース
  手順は CONTRIBUTING のリリース節へ移動した。
- 設計 spec の重複記述を整理した (cli.md 中心)。

## [0.6.3] - 2026-11-16

### Fixed

- kilocode 指示ファイルの項目名が stderr 警告にそのまま出て、改行の
  偽造や ANSI による端末表示の改変が可能だった問題を修正。制御文字は
  U+FFFD に置換される (VULN-001)。

## [0.6.2] - 2026-11-15

### Added

- advisor 言語の決定ソース表示。`--verbose` 実行時に言語を決めた層
  (flag / config / locale / default) を stderr に一行出す。通常出力と
  JSON はバイト同一のまま。
- `LANGUAGE` 環境変数による advisor 言語解決。`LC_ALL` > `LC_MESSAGES` >
  `LANG` がいずれも非日本語・非 `C` のとき、先頭要素のサブタグが `ja`
  なら日本語になる。実効ロケールが `C` / `POSIX` のときは無視する
  (gettext の C 優先に準拠)。
- `cleanup --list` の未読エントリ件数の可視化。読めないエントリがあっても
  一覧は失敗せず、件数を stderr 警告に出す。通常出力と JSON はバイト同一。

### Fixed

- `--apply` 拒否メッセージの harness 群表記を launch 表からの生成にし、
  将来の headless 追加で陳腐化しないようにした。空プラン失敗の文言から
  存在しない raw log 削除の主張を除いた。
- symlink 非解決方針の doc を `sized_path` に正典化し、他3箇所を参照に留めた。

## [0.6.1] - 2026-11-12

### Added

- advisor 言語の最終フォールバックとして locale 解決を追加。
  `--language` も設定ファイルも言語を名指ししないときは `LC_ALL` >
  `LC_MESSAGES` > `LANG` を見て、先頭が `ja` なら日本語、それ以外は
  従来どおりバイト同一の英語になる。

### Changed

- 内部整理（出力は不変）。`--apply` の headless ガード・順序比較子・
  サイズ計算・テスト用スクラッチ配置をヘルパーに集約し、locale 解決の
  文字列往復をやめた。ガードは deny-by-default（ワイルドカードなしの
  網羅 `match`）に戻し、公開 doc の帰属も正した。全テスト green。

### Fixed

- CI の flake とクロスプラットフォーム不整合を修正（タイムアウトテスト
  の余裕、XDG fixture の temp dir 化、golden の LF 固定ほか）。
  公開物・出力に変更はない。

## [0.6.0] - 2026-11-10

### Added

- 対話ガイドの最初にエージェント選択を追加。使う harness (claude /
  opencode / kilocode) を聞き、既定は解決値。`--harness` / `--profile`
  指定時は聞かずにその値を使う。
- ガイドの報告後に次の一手の実行を選べるようにした。`y` で同じ
  harness・scope の `optimize` をその場で実行し、失敗してもガイドは続く。
- ガイドの保存確認の文面を明確化。使っているエージェント名を添えて保存
  可否を尋ね、名前付き保存は `--profile` 名での呼び出しとして説明する。
- `optimize --apply` (headless のみ)。headless 実行の計画本文を取り出し
  て 0600 で保存し、同 harness の対話を開いて適用する。適用は項目ごとの
  予定 diff・解説・`y` / `n` / `q` で進み、触る前に backup を取り、最後に
  適用済みと提案のみのサマリを出す。headless 出力は先頭に提案のみの宣言を
  出す。
- `cleanup`: 保存プランと backup の一覧 (`--list`、引数なしも同じ) と世代
  掃除 (`--keep [N]`、`--keep` だけは既定 10)。ストアを開かずに動く。
- `--language en|ja`: advisor 指示文の出力言語を切り替える。表本体は英語
  のまま。ガイド内実行にも効く。
- ガイドの実行行を再現可能に。headless 時は実行行に `--apply` を含めて
  出す (`saniwalens optimize ... --apply`)。

## [0.5.4] - 2026-11-07

### Added

- 対話ガイド: サブコマンドなし起動（TTY のとき）・`tui`
  サブコマンドで、harness → やりたいこと（doctor / waste / failures）→
  範囲の順に選ぶだけでレポートを表示。実行前後に相当コマンド文を出す。
  実行後は config.toml への保存（default_harness / profile）も選べる。

## [0.5.3] - 2026-11-06

### Added

- 素の Cargo だけで回せる `Makefile` を追加（`make build` / `make test` /
  `make install` ほか、`make check` / `make fmt` / `make clean` /
  `make uninstall`）。Nix や `just` が無い環境でもおなじみの綴りで
  ビルド・テスト・インストールできる。`make install` の既定の置き先は
  `~/.local/bin`（`PREFIX` / `DESTDIR` で変更可）。

### Changed

- 配布クレートの対象外（`justfile` と同等）に `Makefile` を加えた。
  公開物・出力に変更はない。

## [0.5.2] - 2026-11-03

### Added

- レポートビュー 8 つ（usage / inventory / waste / overhead / prompts /
  failures / stuck / doctor）に期間フィルタ（`--since` / `--until` /
  `--last`）を追加。集計が期間に絞られ、引いたウィンドウは freshness 行・
  framing block・JSON の `window` で明示される。フラグ無しの出力は従来と
  バイト同一。`sql` / `analyze` / `optimize` は変更なし（PR #14）。
- `trend` ビュー（2 期間の使用差分）を追加。現在ウィンドウ（既定は直近
  7 日。`--last <N>d|h|w`、`--since`（+ 任意の `--until`）で指定）と直前の
  同じ長さのウィンドウを比較し、種別ごとのイベント集計・スキル別の増減・
  セッション数と subagent の合計を、両ウィンドウの値と差分で行ごとに出す。
  直前ウィンドウにイベントが無い比較は「比較不能」と明示され、-100% と
  いう誤読を生む表示は出ない。既存のビューと `sql` / `analyze` /
  `optimize` の出力は一切変わらない。
- `optimize` の headless 実行に `--timeout <DURATION>` を追加（例:
  `30s`, `2m`, `500ms`）。期限超過で子を kill して reap し、エラーは
  raw log を名指す。既定は無効で、長い実行を勝手に切らない（PR #26）。
- `trend` の JSON に `reason` を追加し、比較不能や実測 0 の理由を
  文字列で返す（PR #15 / #17）。

### Changed

- 起動時解決（設定→フラグ→既定値→ハーネス→ストアパス→旧ストア移行→
  open＋guard）を `Session` モジュールに集約（PR #13）。全コマンドの配線が
  1つの seam になり、不正フラグのエラー表示も従来どおりになった。
- store の ingest を1トランザクションの `IngestBatch` + `Store::ingest` に
  集約し、ストアの open 経路を `Store::open(path, OpenMode)` に統一。
  列オーバーロードの意味の定義を `EVENT_ENCODING` の単一テーブルへ移した。
- `analyze` のハーネス別 dispatch を `Harness::analyze` に集約。入力ルート
  解決と analyzer バージョン鍵を各 adapter へ移し、`cli.rs` は
  dispatch を持たなくなった（4つ目のハーネスは adapter 追加だけで通る）。
- briefing 組立を純粋な `core::findings` へ移設し、上限値（例示数・
  thrash 行数・heavy トークン閾値など）を名前付き定数にした。
- 設定カタログ走査を `catalog_surfaces(harness, roots)` 単一 IF に集約し、
  サイト定義を `Site` のデータ行にした（新 kind は行を足すだけ）。
- `optimize` の配信を `deliver` seam（`DeliveryMode` / `AdvisorLaunch`）に
  切出し、到達不能だった `Option` と `HarnessCopy` の手組みを削除。
- 上記の構造変更は出力が従来と同一: 旧 `821bf1e` バイナリとのE2E出力
  269行がバイト同一、`cargo test` 391件 green。PBI 01-06 は
  `pbi/archived/` にアーカイブ。
- `--format` の宣言を 1 箇所に集約し、ヘルプを実際の受理値（レポートは
  `table | markdown | json`、doctor は `table | json`）に合わせた（PR #24）。
  `doctor --format markdown` は store を開く前に拒否する（PR #17）。
- 期間クエリ用の `events_by_epoch` インデックスを追加した。既存ストアでは
  次回 open 時に作成し、`SCHEMA_VERSION` は変えない（PR #15）。
- 内部構造: CLI を `cli/` 配下へ分割し、windowed flag の宣言を 1 箇所に、
  headless の renderer 選択を harness seam に、`run_headless` を
  `cli/headless.rs` の guard に集約した。出力は不変（PR #15〜#17）。
- ライブラリ API: `saniwalens::store::{SkillUsage, KindRollup, TwoWindow,
  TrendWindowAggregates, SkillDelta, skill_deltas}` は
  `saniwalens::core::trend` へ移動した。互換再輸出はしない（PR #27）。

### Fixed

- `--last` が暦レンジ外を指す場合に丸められる問題と、`trend` の導出
  previous 窓が暦外を指す問題を修正（PR #15）。
- `trend` の point kind で適用外の metric 行が表に出る問題と、`n/a` の
  理由が実際と異なる問題を修正（PR #15）。
- heartbeat が遅延後に burst する問題を修正し、cadence / poll に 0 を
  渡した場合はエラーにした（PR #17 / #21）。

## [0.5.1] - 2026-10-29

### Added

- 設定ファイル（`~/.config/saniwalens/config.toml`）に対応。
  既定ハーネス・既定ストアと名前付きプロファイル（`--profile` で選択）
  を持てる。相対 `db` は config ファイルのあるディレクトリ基準で解決する。

### Changed

- `saniwalens --version` がビルド元の版を名乗る（git タグ由来。ソース
  ビルドの `0.0.0` 表示を解消）。
- `keywords` の `claude` を `coding-agent` に（マルチハーネスの位置づけに合わせる）。

### Fixed

- トークン無しでも CI がグリーンになるよう cachix 手順を条件化。
  リリース側の nix ジョブも同型でスキップする。

## [0.5.0] - 2026-10-28

### Added

- `--harness claude | opencode | kilocode` によるマルチハーネス対応。
  ハーネスごとに独立した SQLite ストアを持ち、分析結果が混ざらない。
- Kilo Code 対応：エディタ `globalStorage` のタスクファイル読み取り、
  トークン行の結合、対話的な `optimize`（`kilo --prompt` セッション起動）。
- opencode 対応：opencode ストアの読み取り、設定カタログ、
  headless / interactive の `optimize` 経路。
- 設定カタログ：commands、agents、skills、`AGENTS.md`、`.kilorules`、
  `kilo.json` の `instructions[]` を計測し、`inventory` / `waste` で
  実際の使用状況と突き合わせる。
- 旧ストアの自動移行：初回起動時に `cclens/` または `agentlens/` を
  `saniwalens/` へ移動し、ハーネス別ファイルも改名する。削除も上書きも
  しない。明示的な `--db` は対象外。
- crates.io への trusted publishing 設定。

### Changed

- ツール名を `saniwalens` に改名。`agentlens` は crates.io で同領域の
  別ツールが取得済みだったため、再改名した。
- 製品文面を coding-agent 横断に汎用化（`AGENTS.md`、README 冒頭と対象範囲、
  クレート文書、flake の説明、アーキテクチャ仕様の一文）。
- GitHub リポジトリを `armaniacs/saniwalens` に、Homebrew tap を
  `armaniacs/homebrew-saniwalens` に。
- `LICENSE` に fork の著作権表示を追加（元の表示は維持）。

### Removed

- Claude Code プラグイン機構を削除（marketplace manifest、
  `plugins/cclens` パック、README の節）。saniwalens はマルチハーネスで、
  Claude Code は主戦場ではない。Claude 専用の用途にはオリジナルの
  `cclens` を案内する。

### Fixed

- ツール失敗の抜粋が JSON エンベロープ全体のまま分類されていた問題を修正。
  実際に運ばれた読めるメッセージで分類するよう unwrapping する。
- work イベントの `started_at` が空のままだった問題を修正。
- 未知のツール名が path-not-found に誤分類されていた問題を修正。
