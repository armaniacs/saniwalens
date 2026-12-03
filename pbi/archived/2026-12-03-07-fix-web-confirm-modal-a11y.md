# PBI: 確認モーダルの UX 強化（Escape・フォーカス トラップ・
# 未確定 confirm のライフサイクル）

## ユーザーストーリー

キーボードとスクリーンリーダーを使う web ユーザーとして、
確認モーダル（apply 確認とブリーフィング編集の 2 種）を
Escape で安全に閉じ、フォーカスがモーダル内で循環してほしい。
なぜなら、現状 Tab でオーバーレイ背後の操作に到達でき、
Escape では閉じられないため、キーボード利用者の破壊的操作の
確認が形だけになっているから。
あわせて、最適化タブから離脱したときに未確定の確認（arm された
ままの modal）が残る挙動を、コンテキスト喪失に合わせて解除したい。

## 優先度

- 順位: 07 / 台帳 2026-12-03-00 の 7 件目
- RICE スコア: 2.4（Reach=3 / Impact=1 / Confidence=80% / Effort=1）
- 根拠: PBI 2026-12-03-01 のレビューで「将来の a11y パス」と
  積まれていたものをユーザーの指示で実施する。破壊的操作の
  確認という安全機構の実効性に関わる

## 背景（レビュー記録の持ち越し）

- 発生源: PBI 2026-12-03-01 ブランチ全体レビューの note-only Minor
  - 両モーダル（`renderConfirmModal` optimize.js ~L855、
    `renderConfirmAskModal` ~L999）に focus trap も Escape もない
  - arm された confirm が nav タブ往復で残る
    （`onNavChange` は per-tab state を clear しない。
    `renderConfirmModal` の `preview` arm も同様）
  - `renderConfirmAskModal` の confirm 文言選択が unknown kind を
    黙って skeleton copy にフォールバックする（~L1007-1016）
  - デッドフィールド `confirmOpen`（app.js ~L138、参照なし）を除去
- 外側クリックで閉じる挙動は既存（decline 扱い）。
  本 PBI はそれをキーボード側に拡張する

## BDD受け入れシナリオ

```gherkin
Scenario: Escape は安全側（decline）で閉じる
  Given 確認モーダルが開いている（apply 確認 / 編集系 confirm の双方）
  When ユーザーが Escape を押す
  Then モーダルは閉じ、確認対象の操作は実行されない
    （outside-click と同じ decline 経路）

Scenario: フォーカスはモーダル内で循環する
  Given 確認モーダルが開いている
  When ユーザーが Tab を繰り返す
  Then フォーカスはモーダル内のコントロール間で循環し、
    背後の操作には到達しない。モーダルを開いた直後の初期フォーカスは
    安全側（cancel/decline）ボタンにある

Scenario: タブ離脱で未確定の確認は解除される
  Given ユーザーが確認モーダルを開いたまま最適化タブから離れる
  When 他のタブへ移動し、再び最適化タブへ戻る
  Then モーダルは再提示されず、arm されていない状態に戻っている
    （操作は再度やり直す必要がある。自動実行はされない）

Scenario: unknown kind は skeleton copy を装わない
  Given confirm 文言の選択に未知の kind が渡る（内部契約違反）
  When モーダルが描画される
  Then skeleton copy を装った誤解を招く文面にはならず、
    開発者に検知可能な形（明示的な分岐の欠落）になる。
    既存の 2 kind の文言と挙動は不変
```

## 受け入れ基準

- [x] 両モーダルで Escape = decline。既存の outside-click/decline/
      accept の挙動は不変
  証拠: wireConfirmDialog がオーバーレイ配線で双方のモーダルに適用
  （optimize.js、5c3be9c）。outside-click 経路は原文のまま再 pin
  （web_asset_contracts.rs:1036-1051、レビュー確認）
- [x] 両モーダルで Tab 循環と初期フォーカス（安全側）。
      モーダルを閉じたら直前のフォーカス位置へ戻る
  証拠: 境界ラップ型トラップ（optimize.js:826-843）、初期フォーカスは
  cancel（safeButton）。arm 時トリガー id 捕捉 + 4 閉鎖経路で復元
  （app.js、レビューが 4 経路すべて確認）。e2e 4 ラップ点を pin
- [x] nav 離脱で arm を解除（`preview` arm と confirmAsk の双方）。
      既存の apply 確認の使用感を壊さない（再クリックで再度 arm される）
  証拠: onNavChange で same-tab ガード後・loadTab 前に解除
  （app.js:1250-1252、契約テストが順序を pin:1173-1191）。
  離脱後に着地した in-flight dry-run も破棄（e2e pin 6）
- [x] `confirmOpen` デッドフィールドを除去
  証拠: assets/e2e の grep で参照ゼロ、契約テストの否定 assert のみ
- [x] confirm 文言選択を明示的な 2 way match にし、unknown で
      skeleton を装わない
  証拠: 既知 2 kind の分岐 + unknown は console.warn して非描画
  （optimize.js:991-1003、レビュー確認）
- [x] e2e で Escape・Tab 循環・nav 離脱解除を pin
  証拠: e2e/tests/16-confirm-modal-keys.spec.ts 6 pin（664a236）。
  Escape はリクエスト数 0 を route カウントで assert
- [x] i18n に新規文字列があれば EN/JA 対称、ja は CP932 内
      （web-check の cp932 ゲートが走る）
  証拠: 新規文字列なし（既存キーを再利用）。条款は充足なしで成立

## テスト戦略

- E2E（15 spec に追加、またはモーダル共通なら既存 idioms に従う）:
  Escape で decline（リクエストなし）、Tab 循環、
  nav 離脱で解除されたこと（戻っても modal なし、
  accept も decline も発火していない）
- 契約テスト（web_asset_contracts.rs）: keydown 配線の pin
  （ Escape が decline 経路を呼ぶこと。既存の outside-click pin と並べる）
- assets 触り: フル cargo test をコミット前に 1 回

## 実装者向け注記

- フォーカス トラップは軽量に自前実装（依存禁止）。
  keydown で Tab を捕まえ、モーダル内の focusable 集合を循環させる。
  モーダル開閉で直前フォーカスの保存と復元
- Escape の global keydown は、モーダルが開いているときだけ効くように
  （SQL エクスプローラ等の既存 Escape 挙動があればそちらを壊さない。
  着手時に grep すること）
- nav 解除の実装場所は `onNavChange`（app.js ~L1189）。
  `state.optimize` の per-tab 状態（`preview`、confirmAsk arm、
  `briefingEditing` も併せて閉じてよいか検討。編集中テキストは
  state ミラーで保持されるため、閉じる＝編集モード解除でも
  テキストは失われない。判断と理由を報告に書く）
- レビュー記録の行番号は目安。着手時に再確認

## 見積もり

2（a11y 実装 + e2e 誘発工作）

## Definition of Done

- [x] 全 BDD シナリオが自動テストとして実装されパスする
  証拠: 契約テスト 4 pin（RED→GREEN 17/17）+ e2e 6 pin
- [x] full cargo test / web-check / e2e（15 spec + 追加分）がグリーン
  証拠: cargo 1504（46 suites）/ web-check ok / e2e 59 passed
  （11-progress-digest は本ラウンド以前からの既知 flaky、リトライ グリーン、
  差分は reload/digest/boot に非接触で無関係を確認）
- [x] コードレビュー完了
  証拠: タスクレビュー spec 準拠（Important 1 = コメント em dash 4 行、
  e1d7421 で解消済み）。ラウンド全体レビューは doc 1 行修正 2 件のみを
  fix-before-merge と判定（5266327 で解消済み、コードは merge-ready）
- [x] CHANGELOG の [Unreleased] に利用者視点の 1 行追記
  証拠: Fixed 行（8598ec3、全体レビューが差分と突き合わせて正確と確認）
- [x] docs/specs/web.md の該当 bullet（Briefing draft editing /
      Frontend Architecture）と実装が一致（spec-sync）
  証拠: Confirm-dialogs bullet + Briefing-draft bullet（8598ec3）。
  閉鎖経路の句は全体レビュー指摘を 5266327 で修正済み
