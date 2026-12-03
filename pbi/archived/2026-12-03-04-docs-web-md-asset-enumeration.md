# PBI: docs/specs/web.md の asset 列挙を実ファイル一式と一致させる

## ユーザーストーリー

web ダッシュボードの asset を初めて触る開発者として、
`docs/specs/web.md` の asset 列挙が `src/web/assets.rs` の `ASSETS` の
実体と一致していてほしい。なぜなら、列挙が部分的だと（boot.js /
guide.js / workflow.js が欠落）埋め込み配線（ASSETS + include_str!）の
全体像を spec から把握できず、新規 asset 追加時の配線漏れに気づけない
から。

## 優先度

- 順位: 04 / 全候補数 4
- RICE スコア: 2.0（Reach=2 / Impact=0.5 / Confidence=100% / Effort=0.5）
- 根拠: 開発者向け spec の正確性。欠落は本ブランチより前から存在
  （briefing-diff.js は特徴バレット側で既に記載済み）で、
  完全列挙の価値は堅実だが緊急性はない
- 依存: 02（dash sweep）と同一ファイルのため、必ず 02 の後に実施する

## 背景

- 発生源: PBI 2026-12-03-01（archived）のブランチ全体レビュー裁定
  「web.md ~471-477 の列挙は部分更新。boot/guide/workflow.js の欠落は
  本ブランチ以前から。『ベストエフォートの例』と明記するか、
  別途完全化するか → 本 PBI で決着させる」
- 本 PBI の第一案: 完全列挙。`src/web/assets.rs` の `ASSETS` を
  source of truth とし、spec はそれを写す。将来の drift 防止のため、
  列挙の直前に「実体は ASSETS 定数」の参照注記を 1 行添える

## BDD受け入れシナリオ

```gherkin
Scenario: 列挙が実体と一致する
  Given docs/specs/web.md の asset 列挙セクションがある
  When src/web/assets.rs の ASSETS 定数と照合する
  Then 列挙は ASSETS の全エントリを含み、過不足がない

Scenario: 新規 asset を追加する開発者が手順をたどれる
  Given 開発者が新しい asset ファイルを追加したい
  When spec の列挙と参照注記を読む
  Then ASSETS への登録と include_str! の配線という手順が
    spec からたどれる
```

## 受け入れ基準

- [x] 列挙が ASSETS の全エントリと一致する（照合コマンドの証拠を残す）
  証拠: 8fd7679、ASSETS 抽出との照合 15/15 同順（pbi04-report.md）。
  ラウンド全体レビューでも src/web/assets.rs:19-114 と照合
- [x] 列挙の直前に「実体は ASSETS 定数」の参照注記がある
  証拠: "The canonical asset list is the `ASSETS` constant..." の
  参照注記と配線手順（新規 asset は ASSETS に include_str! で登録）を追記
- [x] 差分は docs のみ。実装コードは触らない
  証拠: numstat 8/4、docs/specs/web.md のみ
- [x] prose/doctor 系の既存ゲートがグリーン
  証拠: prose_reference_gate + doctor_prose_sanitized 14 passed

## テスト戦略

- 機械照合: `grep` で ASSETS エントリと列挙行を突き合わせる
  （証拠として報告に貼る）
- 既存ゲート: prose/doctor 系テスト一式
- 単体テストの追加は不要

## 実装者向け注記

- `02 docs-web-md-dash-sweep` の後に着手すること（同一ファイル排他）
- 列挙の様式は既存行に倣う。説明の粒度を上げすぎない
  （spec は契約の書き場所であり、チュートリアルではない）
- 文字種規約（CP932、U+2014 禁止・U+2015 使用）を守ること

## 見積もり

1（照合 + docs 編集のみ）

## Definition of Done

- [x] 全 BDD シナリオが検証手順として実行され、証拠が残る
  証拠: pbi04-report.md（ASSETS vs 列挙の対照表。初回の抽出
  正規表現の誤りを訂正した経緯も記録）
- [x] 既存テスト一式と合わせてグリーン
  証拠: prose 系ゲート 14 passed
- [x] コードレビュー完了
  証拠: コントローラ検査 + ラウンド全体レビュー（agenda 1 で
  15/15 同順と U+2014 ゼロを確認）
- [x] 変更は docs のみ（コード・テストに影響がないことの確認を報告に明記）
  証拠: レビュー agenda 6（should-not-ship）で実装コード無変更を確認
