import re
with open('docs/card-implementation-diff.md', 'r', encoding='utf-8') as f:
    content = f.read()

# Fix first conflict block
content = re.sub(
    r'\|\| `src/cards/\*\.rs` が定義するカードID \| 284 \|\n\|\| 同・定義の総数\(人数別バリアントを含む\) \| 290 \|\n\|\| 一次台帳が「実装済み」と主張するID \| 34 \|\n\|\| 差分が1件以上あるカード \| 257 \|\n\|\| うち\*\*重い差分\*\*\(下記3節\) \| 18 \|\n\|\| 情報提供の差分だけのカード \| 238 \|\n=======\n\|\| `src/cards/\*\.rs` が定義するカードID \| 285 \|\n\|\| 同・定義の総数\(人数別バリアントを含む\) \| 291 \|\n\|\| 一次台帳が「実装済み」と主張するID \| 34 \|\n\|\| 差分が1件以上あるカード \| 258 \|\n\|\| うち\*\*重い差分\*\*\(下記3節\) \| 18 \|\n\|\| 情報提供の差分だけのカード \| 239 \|\n>>>>>>> origin/main',
    '|| `src/cards/*.rs` が定義するカードID | 285 |\n|| 同・定義の総数(人数別バリアントを含む) | 291 |\n|| 一次台帳が「実装済み」と主張するID | 34 |\n|| 差分が1件以上あるカード | 258 |\n|| うち**重い差分**(下記3節) | 18 |\n|| 情報提供の差分だけのカード | 239 |',
    content
)

# Fix second conflict block
content = re.sub(
    r'- コードにあるが一次台帳が未実装と主張するID: 250 件\n=======\n- コードにあるが一次台帳が未実装と主張するID: 251 件\n>>>>>>> origin/main',
    '- コードにあるが一次台帳が未実装と主張するID: 251 件',
    content
)

# Fix third conflict block
content = re.sub(
    r'\|\| `preliminary-says-unimplemented` \| 情報提供 \| 250 \|\n=======\n\|\| `preliminary-says-unimplemented` \| 情報提供 \| 251 \|\n>>>>>>> origin/main',
    '|| `preliminary-says-unimplemented` | 情報提供 | 251 |',
    content
)

with open('docs/card-implementation-diff.md', 'w', encoding='utf-8') as f:
    f.write(content)
print('Done')