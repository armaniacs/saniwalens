# PBI（棚）: コード署名 / notarization（ON HOLD・着手禁止ゲート付き）

## ユーザーストーリー

`saniwalens.app` を配布する所有者として、Gatekeeper の警告無しで開ける
署名済み・notarization 済みの `.app` を出したい。なぜなら、未署名 `.app`
の初回起動は「右クリック → 開く」や Open Anyway の迂回手順を毎利用者に
強いるから。

## 状態: ON HOLD（着手禁止）

- **発火条件**: 所有者が Apple Developer Program（年額課金）や Azure
  Trusted Signing 等の支払いを明示的に承認したとき。それまで本 PBI への
  着手は禁止する。
- **spec の裏付け**: `docs/specs/gui.md` は「Code signing / notarization
  is ON HOLD: paid signing ... recorded as backlog PBIs, never half-
  configured silently」と明言する。本 PBI はその記録先であり、
  2026-12-04 の棚卸しで「spec が backlog PBI 化を明言しているのに
  `pbi/` に該当ファイルが無い」不整合を解消するために起票した。
- **現状（2026-12-04 時点の実装確認済み）**:
  - `scripts/build-macos-app.sh` に codesign 工程は一切無い
    （grep で確認。ad-hoc 署名すら無い完全未署名）
  - README（両言語）は初回起動の手順（Open Anyway / xattr 削除）と
    `shasum -a 256 -c`、`gh attestation verify` を既に案内している
  - CI リリースは ditto 圧縮の zip + SHA256SUMS.txt + provenance attestation

## 禁止事項（発火前）

- CI への署名秘密（証明書・API キー）の配置
- `build-macos-app.sh` への署名フラグの半端な追加（黙って壊れる既定の作成）
- notarization の部分適用（staple 無し配布等）

## 受け入れ条件（発火後に詳細化する。現時点では目安）

- [ ] 署名方式の選定記録（Apple Developer Program vs Azure Trusted
  Signing、費用と保有期間込み）が残る
- [ ] `build-macos-app.sh` に codesign + notarytool 工程が追加される
  （環境変数が無い場合は工程ごと skip し、未署名ビルドを壊さない）
- [ ] CI secrets の整理とリリースワークフローへの接続が完了する
- [ ] 未署名の既有検証（`e2e-gui.sh` 全 8 検証）が同一結果になる
  （署名は追加工程であり、既存ゲートを変えない）
- [ ] README（両言語）に署名有無による初回起動手順の差分を記載する
- [ ] docs/specs/gui.md の ON HOLD 箇所を着地済みへ同期する

## 出典

- `docs/specs/gui.md` の「Code signing / notarization is ON HOLD」節と
  Roadmap の ON HOLD 行
- 2026-12-04 の最終レビュー後棚卸し（ユーザー承認: 「全部やる」）
