# PBI: web 最適化画面のブリーフィング プレビュー編集（編集済みテキストでプラン生成）

## ユーザーストーリー

`saniwalens web` の最適化画面を使う agent 利用者として、
生成されたブリーフィングのプレビューを**その場で直接編集**し、
**編集済みテキストをそのまま headless プラン生成に渡せる**ようにしたい。
なぜなら、注文（directives）の追記だけでは表現できない構成変更
（不要なセクションの削除、数値の強調、指示の組み替え）を、
advisor に渡す前に反映したいから。

## ビジネス価値

- advisor への渡し文（ブリーフィング）がユーザーの意図どおりになるため、
  プラン生成のやり直し（生成 → 気に入らない → 注文を変えて再生成）が減る
- 測定: 編集機能の利用回数と、編集後プランの採用（apply）まで到達する率
  （web の利用統計が無い間は、手動確認と e2e の成立で判断）

## 背景（設計メモ）

- 設計相談の結果、アプローチ A（plan API にテキスト上書きを追加）を採用。
  B（編集を directives に逆変換）は不可能、C（サーバ保管ドラフト）は
  「その場限り」という選択に反するため不採用
- 契約の詳細は `docs/specs/web.md` の Action Endpoints 節と
  Frontend Architecture 節に追記済み（本 PBI と同一変更として更新した）
- 対話リファイン（headless advisor とのターン制修正）は後続 PBI。
  本 PBI のドラフト機構（編集 → 差分表示 → dirty 状態）がその継ぎ目になる

## BDD受け入れシナリオ

```gherkin
Scenario: プレビューを編集してプランを生成する
  Given headless harness（opencode）で最適化画面を開き、
    ブリーフィングのプレビューが表示されている
  When ユーザーが「編集」を開き、本文を書き換えて「この内容で使う」を押す
  Then プレビューに戻り、編集済みのバッジと生成版との差分（+n/-m 行）が表示される
  When ユーザーがプラン生成を開始する
  Then プラン生成は編集済みテキストを使って実行される
    （サーバはブリーフィングを再生成しない）

Scenario: 編集を破棄する
  Given ユーザーがプレビューを編集モードにしている
  When ユーザーが「キャンセル」を押す
  Then テキストは編集前の生成版に戻り、バッジと差分表示は消える

Scenario: 主要セクションをすべて削ったときの警告
  Given 生成版ブリーフィングに複数のセクション見出しがある
  When ユーザーが見出しをすべて削って編集を確定する
  Then 警告が表示され、プラン生成を開始するときに確認を求められる
  When ユーザーが確認に応じる
  Then プラン生成は編集済みテキストで実行される（拒否はしない）

Scenario: 再生成時に編集内容を破棄する確認
  Given ユーザーがプレビューを編集済みである
  When ユーザーが「ブリーフィングを生成」を押し直す
  Then 編集内容を破棄してよいか確認が入る
  When ユーザーが破棄を承諾する
  Then プレビューは新しく生成されたテキストに置き換わる

Scenario: 編集済みテキストと注文の同時利用は拒否される
  Given ユーザーがプレビューを編集済みで、注文も 1 件追加している
  When プラン生成を開始する
  Then 画面に排他エラーが表示され、プラン生成は始まらない

Scenario: 編集済みテキストが空または大きすぎる
  Given ユーザーがプレビューの中身を空にする、または上限を超える大きさにする
  When プラン生成を開始する
  Then 対応するエラーが表示され、プラン生成は始まらない
```

## 受け入れ基準

- [x] プレビューの編集（textarea への切替、apply/cancel）ができ、
      確定後に「編集済み」バッジと生成版との行差分サマリが出る
  証拠: e2e 15 spec が apply（badge と `+2/-2 lines` の差分サマリ）と
  cancel（badge/差分の消失、生成版への復帰）の両面を確認
  （`e2e/tests/15-briefing-edit.spec.ts`、cancel は仕上げタスクで追加）。
- [x] 編集済みドラフトがあるとき、プラン生成リクエストは
      `briefing`（編集済み全文）を送り、サーバは再レンダリングせず
      そのテキストを advisor に渡す（一時ファイルの内容で検証）
  証拠: `tests/web_optimize_api.rs` の
  `a_plan_job_with_a_briefing_override_sends_it_verbatim`（スタブ子が
  キャプチャした一時ファイルが要求の `briefing` とバイト一致、見出しを
  持たない編集文で再レンダ不在を証明）＋ e2e が plan ルートのボディに
  編集済み全文が乗ることを確認。
- [x] `briefing` と非空 `directives` の同時送信は 400
      （`briefing_directives_conflict`）。frozen の 409 は常に最先頭、
      body の 400 は対話型 409 より先（既存の directives 検証と同じ順位）
  証拠: `briefing_override_body_validation_over_http` が conflict 400 と
  claude（対話型）で body 400 が 409 に先立つことを確認。frozen 最先頭は
  `frozen_rejects_plan_apply_rollback_but_allows_briefing` の conflict
  ボディに対して `frozen_mode` 409 が先に返るケースで確認。シナリオ 5 の
  表示節（排他エラーの画面表示）は e2e も自動化:
  `e2e/tests/15-briefing-edit.spec.ts` の
  `a draft and a directive together refuse the plan start and keep both`
  が、400 の error 形で応答したときのプラン節エラー表示、非実行
  （進行バー／ジョブ取得なし）、ドラフトと注文の双方の存続を確認。
- [x] trim 後の空文字は 400（`briefing_empty`）、
      256 KiB（`BRIEFING_OVERRIDE_MAX_BYTES`）超過は 400
      （`briefing_too_large`）
  証拠: 同 HTTP テストが `briefing_empty` と `briefing_too_large`
  （メッセージが真の上限 262144 を名指し）を確認し、`src/web/optimize.rs`
  の単体が上限ちょうど OK／+1 拒否／マルチバイトの境界を確認。
- [x] 対話型 harness の 409 と `--frozen` の 409 の順位は変更しない
      （frozen が最先頭、body 400 が interactive 409 より先）
  証拠: 上記 2 テストの frozen ケースと claude ケースが順位を pin
  （既存順位のまま、変更テストなしでグリーン）。
- [x] 生成版の `##` 見出しがすべて消えた編集は警告+確認どまり（拒否しない）
  証拠: e2e headings シナリオが警告バナー、Back での拒否（リクエスト
  0 件）、承認での実行（編集文のままで起票）を確認。分岐本体は
  `e2e/scripts/briefing-diff.test.mjs` の純関数単体で pin。
- [x] 再生成・ドラフト変更時に、実行中/完了したプランの
      result/selection/preview が無効化される（既存の target 変更と同じ規律）
  証拠: `tests/web_asset_contracts.rs` が `invalidatePlanOutcome` の
  定義 1 箇所と draft 変更時の呼び出しを pin（apply/cancel/confirm 承認
  も呼ぶ。参照数 >= 4 の契約）＋ e2e 再生成シナリオが badge 消失まで確認。
- [x] ドラフトは保存されない（リロードで消える）。localStorage 不使用
  証拠: `briefingDraft` はメモリ state のみ（app.js の注記どおり）。
  assets.rs のゲートが全 asset で `localStorage.` 不使用を pin
  （トークンの sessionStorage のみ例外）。
- [x] CLI 再現コマンドの下に「生成版を再現するコマンド（編集内容は含まれない）」
      の注記が出る
  証拠: optimize.js の `.briefing-cli-note`（`optimize.cli_note_generated`）
  を e2e apply シナリオが "reproduces the generated briefing" で pin。
- [x] EN/JA 両方の文言が用意され、UI 表示文字列は文字種規約（CP932）内
  証拠: web-check の i18n en/ja パリティ（キー名・プレースホルダ）と
  Rust 側 dead-key ゲートがグリーン。新規 UI 文字列の CP932 符号化は
  手動確認済み（この文字種の自動ゲートは無い）。

## テスト戦略（t_wadaスタイル）

### E2Eテスト（e2e/、Playwright）

- 編集 → 確定 → 差分サマリ表示 → プラン開始リクエストのボディに
  `briefing` が乗ること（ルートのインターセプトで検証）
- 全見出し削除時の警告バナーと confirm
- 再生成時の破棄 confirm と、confirm 後のプレビュー置き換え

### 統合テスト（tests/web_optimize_api.rs の隣）

- `POST /api/optimize/plan` が `briefing` を受け、ワーカーが
  再レンダリングせず渡されたテキストを `BriefingFile` 経由で
  advisor に渡すこと（一時ファイル内容の検証。既存 plan job テストの
  パターンに従う）
- 排他・空・上限の 400、interactive 409 / frozen 409 の先行

### 単体テスト

- `resolve_scope_request` の上書き検証（排他、trim 空、バイト上限）。
  上限値は定数 `BRIEFING_OVERRIDE_MAX_BYTES` として最長/最短の境界テスト

## 実装アプローチ

- **Outside-In**: E2E（編集フロー）の失敗 → 統合（plan API の `briefing`
  経路）の失敗 → 単体（検証ロジック）の失敗 → 実装 → グリーン → リファクタリング
- **Red-Green-Refactor** を各レイヤーで適用
- 実装は subagent-driven-development（実装者サブエージェント + タスクレビュー）
  を想定

## 見積もり

5（Rust の plan 経路 1 本と JS の 1 画面、e2e 3 本で 1 スプリント内）

## 技術的考慮事項

- 依存関係: なし（既存 Slice 4 の上に重ねる。外部ライブラリ不使用 ―
  行差分はクライアント側で自前実装）
- テスタビリティ: plan ワーカーは既存の `PlanRunParams` に
  `briefing: Option<String>` を 1 フィールド足す形。UI は
  `optimize.js` 内で完結
- セキュリティ: 上書きテキストは `directives` と同じ信頼クラス
  （トークン認証済みローカルクライアントが自分の advisor に渡す文書）。
  下流の人間ゲート（行単位 Diff レビュー → y/n/q、SHA-256 照合、
  許可パス境界）は不変。サイズ上限だけ新設
- 非機能要件: オフライン完結（外部リクエストなし）、
  ステートレス維持（サーバはドラフトを保存しない）

## 実装者向け注記

### 現状コードの確認

（2026-12-03 時点で確認済み。着手時に再確認すること）

```bash
grep -n "briefing" src/web/optimize.rs | head -20
grep -n "briefing\|directives" src/web/assets/optimize.js | head -20
```

- plan API は `OptimizeScopeRequest`（harness/scope/language/directives）を
  パースし、`resolve_scope_request` で検証、interactive は 409、
  ワーカー（`run_plan_job` 付近）が `render_briefing_with_directives`
  で再レンダリングして `write_private_tempfile` → `BriefingFile`
- UI のプレビューは読み取り専用 `<pre>`（`optimize.js` の
  `briefing-preview` details）。注文エディタのキーストローク規律
  （repaint しない）が `tests/web_asset_contracts.rs` にピンされている ―
  編集 textarea も同じ規律に従うこと
- 契約は `docs/specs/web.md` に追記済み（briefing/plan の各段落、
  async discipline、新しい "Briefing draft editing" バレット）。
  spec-sync のゲート対象なので、実装と同時に corrupt させないこと

### 実装手順

1. E2E を先に書く（編集フロー 3 本が失敗することを確認）
2. `OptimizeScopeRequest` に `briefing: Option<String>` を追加し、
   `resolve_scope_request` で排他・空・上限を検証（単体テスト先行）。
   `PlanRunParams` への受け渡しと、ワーカーの再レンダリング分岐を実装
   （統合テストで一時ファイル内容を検証）
3. `optimize.js` に編集 UI（textarea 切替、apply/cancel、行差分サマリ、
   バッジ、警告、confirm、プラン開始ボタンの文言、CLI 注記）を実装し、
   `i18n.js` に EN/JA 文言を追加（E2E がグリーンになるまで）
4. 再生成・ドラフト変更時のプラン結果無効化を既存の generation 規律に接続
5. リファクタリング: 差分ヘルパーの純関数化、テストの重複整理

### 落とし穴

- 編集 textarea のキーストロークで再描画すると既存の注文エディタと
  同じ事故（IME 確定中の Enter、フォーカス喪失）が起きる。
  `isComposing` 規律と repaint 規律をまず読むこと
- ワーカーは現状「必ず再レンダリング」が前提なので、`briefing` がある
  経路で findings を使いにいかない分岐を忘れないこと。
  ストア存在チェック（`store_not_found`）はリクエストスレッドの
  既有ゲートとしてそのまま残す（最適化画面自体が分析済みストア前提なので、
  緩めない。この挙動を統合テストで固定する）
- `briefing` と `directives` の排他は「非空 directives」が条件。
  空配列や空文字列の directives は排他違反に数えない
- プラン結果の無効化は jobId 比較（`isCurrentPlanJob`）で既に張られている。
  ドラフト変更で generation を進める実装を既存ヘルパーの外に
  新規作りしないこと
- 行差分を自前実装するとき、巨大テキストでの O(n²) を避ける
  （行単位の単純 LCS で十分か、頭打ちの上限を設けるか。上限でよい）

## Definition of Done

- [x] 全 BDD シナリオが自動テストとして実装されパスする
  証拠: シナリオ 1〜4 は e2e 15 spec（編集破棄の cancel シナリオを
  仕上げタスクで追加）。シナリオ 5 の排他拒否は統合
  （`briefing_override_body_validation_over_http`）と単体
  （`resolve_scope_request` 検証）で pin、表示節は e2e も自動化
  （15 spec の
  `a draft and a directive together refuse the plan start and keep both`:
  排他バナー、非実行、両文書の存続）。シナリオ 6 の空／上限の拒否は
  同じ統合・単体で pin、画面表示は共通の plan エラー経路に乗る。
- [x] E2E/統合/単体の 3 層が揃い、既存のテスト一式と合わせてグリーン
  証拠: cargo test 1498 passed / 0 failed、web-check 45 passed、
  playwright 50 passed（2026-12-03、仕上げタスクのゲート実行）。
- [x] `docs/specs/web.md` と実装が一致している（spec-sync ゲートを通る）
  証拠: 仕上げタスクで読み合わせ（エラーコード名・定数名・順位の記述を
  確認、413 不変条件を残差ケース付きの実態に修正、差分ヘルパーの
  新モジュール名 `briefing-diff.js` を反映）。
- [x] コードレビュー完了（タスクレビュー + ブランチ全体レビュー）
  証拠: Task 1／Task 2／修正ラウンド／Task 3 のタスクレビューはすべて
  Approved（Critical・Important 0。`copy` 移動の指摘は反証により取り下げ）。
  ブランチ全体レビュー（`2394eb7..b9a6217`、11 コミット）も完了:
  spec と実装の最終突合・継ぎ目・セキュリティ不変点・保留案件の裁定を実施し、
  指摘は docs 1 文字の修正（U+2014 → U+2015）のみ、残り 4 件は後続 PBI
  行きと裁定。
- [x] リファクタリング完了（グリーン後）
  証拠: 差分ヘルパー 2 関数と行上限定数を import ゼロの純モジュール
  `src/web/assets/briefing-diff.js` に分離（optimize.js / app.js は
  import に切り替え、挙動は不変）。検証ラダーは既存の早期 return 形式と
  一致していた（変更不要と確認）。
- [x] CHANGELOG.md の [Unreleased] に利用者視点の記述を追加
  証拠: Added の `saniwalens web` エントリの Slice サブブレット群の後に
  編集機能の 1 行を追記（CP932 内）。
