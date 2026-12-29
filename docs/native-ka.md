# Atlas RS 0.15 • ჰოსტში დაყენება

## სწრაფი დაწყება

საჭიროა Linux x86_64, systemd-ის მომხმარებლის სესია, busctl, cgroup v2, PSI, bubblewrap, Python 3 და Git. გამოიყენეთ მხოლოდ სანდო პროექტი. ბრძანებები გაუშვით Rust-ის პროექტის დირექტორიიდან. PROJECT უნდა მიუთითებდეს სამიზნე პროექტზე, რომლის tests/ საქაღალდაში Python unittest ტესტებია. გამზადებული ბინარის გამოყენებისას გამოტოვეთ კომპილაცია და KERNEL-ში მიუთითეთ მისი მუდმივი აბსოლუტური გზა.

```bash
cargo build --locked --release --bin atlas-kernel
KERNEL="$(realpath "${CARGO_TARGET_DIR:-target}/release/atlas-kernel")"
PROJECT=/absolute/path/to/project
HOST=claude
"$KERNEL" native install "$HOST" "$PROJECT"
"$KERNEL" native doctor "$HOST" "$PROJECT"
"$KERNEL" native route "$HOST" "$PROJECT" 2
```

აირჩიეთ ერთი სტრიქონი. ხელმისაწვდომი უნდა იყოს მხოლოდ არჩეული CLI და მისი ანგარიში. install, doctor, route და verify მოდელს არ იძახებს.

| HOST | პროექტის ფაილი | ჰოსტში გასააქტიურებელი სახელი | CLI |
|---|---|---|---|
| claude | .claude/skills/atlas-claude/SKILL.md | /atlas-claude | claude |
| codex | .agents/skills/atlas-codex/SKILL.md | $atlas-codex | codex |
| agy | .agent/skills/atlas-agy/SKILL.md | /atlas-agy | agy |
| opencode | .opencode/skills/atlas-opencode/SKILL.md | Use the atlas-opencode skill | ~/.opencode/bin/opencode |

გახსენით პროექტი ახალ სესიაში. მაგალითად, Claude-ში ჩაწერეთ `/atlas-claude Verify test_verdict.py`. ჩაშენებული ბრძანება საჭიროებს ჰოსტის ნებართვას და ბინარისა და systemd-ის ხელმისაწვდომობას. თუ ჰოსტის shell ამას ვერ უზრუნველყოფს, გამოიყენეთ ქვემოთ მოცემული session ფორმა. პროექტში ინსტალაცია ამატებს ერთ SKILL.md-ს. მასში ლოკალური აბსოლუტური გზებია. გაზიარებულ რეპოზიტორიაში გამოქვეყნებამდე გადახედეთ git status-ს.

## ჩაშენებული session ბრძანება

ეს ბრძანება იყენებს ანგარიშს და ხარჯავს მოდელის ლიმიტს. ქვემოთ მოცემული ტესტები ეკუთვნის Atlas v5-ს. სხვა პროექტისთვის მიუთითეთ თქვენი ტესტის შაბლონი. ამ კომპიუტერზე OpenCode CLI-ის გზაა ~/.opencode/bin/opencode.

```bash
case "$HOST" in
  claude) CLI="$(command -v claude)"; SUITE=test_verdict.py ;;
  codex) CLI="$(command -v codex)"; SUITE=test_resume.py ;;
  agy) CLI="$(command -v agy)"; SUITE=test_plandag.py ;;
  opencode) CLI="$HOME/.opencode/bin/opencode"; SUITE='test_runsignal*.py' ;;
esac
TRACE=$(mktemp)
"$KERNEL" native session "$HOST" "$PROJECT" "$SUITE" "$CLI" >"$TRACE"
python3 -I tools/native_receipt.py "$KERNEL" "$HOST" "$PROJECT" "$SUITE" "$TRACE"
```

ბოლო ბრძანება ჟურნალში ეძებს ხელსაწყოს შედეგს და იგივე ტესტს ბირთვიდან თავიდან უშვებს. ის ადარებს კოდის ხეს, პოლიტიკას, ბინარის ჰეშს, ჰოსტს და ტესტების რაოდენობას. თითო გაშვების service ID უნდა განსხვავდებოდეს. ჟურნალი პირადია და შეიძლება შეიცავდეს კონტექსტსა და ანგარიშის მეტამონაცემებს. ნუ ატვირთავთ მას საჯაროდ. თუ მხოლოდ გადამოწმება გჭირდებათ, პირდაპირ გამოიყენეთ შემდეგი ბრძანება.

```bash
"$KERNEL" native verify "$HOST" "$PROJECT" "$SUITE"
```

Claude, Codex და OpenCode session რეჟიმში იღებენ მხოლოდ ამ გაშვებისთვის შექმნილ MCP კონფიგურაციას. atlas_verify ერთ MCP პროცესში ერთ კონკრეტულ შაბლონს ერთხელ იღებს. Codex-ში ამ ხელსაწყოს ერთჯერადი ნებართვა აუცილებელი აღმოჩნდა, რადგან exec ინტერაქტიულ დადასტურებას ვერ იღებს. AGY-ის შემთხვევაში გამოიყენება Skill და პირდაპირი shell ბრძანება. AGY-ის პირველი მცდელობა დასრულდა კოდით 127, რადგან ბინარი იმ გარემოში არ ჩანდა. შემდეგ იგივე ბრძანება წარმატებით შესრულდა. AGY-ის მხარეს ერთჯერადობას MCP არ აკონტროლებს.

session პროცესს არჩეული CLI ცვლის. მისი გამოსვლის კოდი ჰოსტის კოდია. გადაამოწმეთ მიღებული ხელსაწყოს ჩანაწერი. ადგილობრივი ანგარიში ციფრულად ხელმოწერილი არ არის. სესია მუშაობს მომხმარებლის CLI-ის გარემოში, Atlas-ის მუშაკებისთვის განკუთვნილი cgroup-ის გარეთ. ტესტს Linux-ის იზოლირებული შემმოწმებელი უშვებს 256 MiB და 85 წამის ზღვრებით. TestSignal ადასტურებს ამ შაბლონის აქტიურ ტესტებს. ცვლილება ავტომატურად არ გამოიყენება.

## მრავალაგენტიანი მუშაობა და აღდგენა

route აჩვენებს ერთჰოსტიანი გეგმის როლებს. policy ქმნის მის JSON პოლიტიკას. 1–6 ნიშნავს კოდის დამოუკიდებელი უბნების რაოდენობას. ერთი უბანი ექვს გამოძახებას მოითხოვს, ორი უბანი რვას. ეს ბრძანებები მოდელის გამოყენებას არ იწყებს. ყველა როლის გასაშვებად საჭიროა ცალკე, ოპერატორის მიერ დამტკიცებული ამოცანა. ქვემოთ მოცემულია ორი უბნის მაგალითი ძველი Atlas-ის სუფთა ასლზე. საჭიროა Python 3.11 ან ახალი დამხმარე სკრიპტებისთვის.

```bash
umask 077
RUN=$(mktemp -d)
echo "$RUN"
export ATLAS_RECOVERY_OWNER="$(id -un)"
"$KERNEL" native policy "$HOST" "$PROJECT" 2 >"$RUN/policy.json"
python3 -I tools/new_host_task.py fixtures/hosts/joint.task.json "$RUN/task.json"
python3 -I tools/register_hosts.py "$RUN/hosts.json" --allow-requested-only "--$HOST" "$CLI"
"$KERNEL" local-start "$PROJECT" "$RUN/policy.json" "$RUN/task.json" "$RUN/state" 8 "$RUN/hosts.json"
```

შეინახეთ RUN პროექტის გარეთ. აღდგენისთვის გამოიყენეთ local-resume იმავე ფაილებითა და ბინარით. Claude-ის გარდა სამ ჰოსტზე --allow-requested-only ნიშნავს, რომ მიღებულ პასუხში მოდელის ზუსტი იდენტობა ყოველთვის ვერ დასტურდება. ცოცხალი native ცდები იყო ვალიდაცია. მრავალაგენტიანი კოდის გენერაციის ძრავის [აღწერა და საზღვრები](hosts-ka.md) ცალკეა. შეტანილი Skill მოდელის დამატებით სესიებს თვითნებურად არ უშვებს.

## პაკეტის ალტერნატიული ფორმა

თუ პროექტის Skill-ის ნაცვლად გჭირდებათ plugin დირექტორია, ჯერ წაშალეთ ამავე ჰოსტის install ფორმა. შემდეგ გამოიყენეთ `"$KERNEL" native package "$HOST" "$PROJECT"`. მიიღებთ პროექტზე მიბმულ .atlas/plugins/atlas-HOST დირექტორიას. ეს ბრძანება არ აქვეყნებს პაკეტს და არ ცვლის გლობალურ პარამეტრებს. package რეჟიმში ჰოსტი საკუთარ loader-ს იყენებს. ჩაშენებული session განკუთვნილია install რეჟიმისთვის.

- Claude-ის შემთხვევაში გამოიყენეთ `claude --plugin-dir "$PROJECT/.atlas/plugins/atlas-claude"` და `/atlas-rs:atlas-claude`. მანიფესტმა გაიარა claude plugin validate --strict.
- Codex-ის დირექტორიაში არის .codex-plugin/plugin.json და .agents/plugins/marketplace.json. ცალკე სატესტო CODEX_HOME-ში წარმატებით შესრულდა `codex plugin marketplace add "$PROJECT/.atlas/plugins/atlas-codex"` და `codex plugin add atlas-rs@atlas-local`.
- AGY-ის პაკეტი შეიცავს .antigravity-plugin/plugin.json-ს. agy plugin validate --strict ამოიცნობს ერთ Skill-ს. საშუალება ადგილობრივი დირექტორიის დაყენებისთვის გადაამოწმეთ თქვენი CLI-ის plugin install რეჟიმში.
- OpenCode იყენებს პირდაპირ native install-ს. JavaScript-ის დამატებითი პაკეტი არ სჭირდება.

## განახლება და წაშლა

```bash
"$KERNEL" native remove "$HOST" "$PROJECT"
```

წაშლამდე გამოიყენეთ ის ბინარი, რომლითაც დააყენეთ. განახლებისას ჯერ წაშალეთ ძველი ვერსია, შემდეგ ახალი ბინარით გაუშვით install. სხვა მომხმარებლის ფაილი, შეცვლილი Skill ან ბინარის ახალი გზა უარყოფას იწვევს. ჰოსტის საკუთარ კატალოგში ხელით დაყენებული ასლის წაშლა იმავე ჰოსტის მენეჯერით ხდება. ბინარისა და პროექტის მდებარეობის შეცვლისას საჭიროა ხელახალი მიბმა. დაიცავით ბინარის დირექტორია ცვლილებებისგან. ჰეში არ ცვლის სანდო დისტრიბუციის არხს.

[ცოცხალი შედეგები](native-results.json) მიღებულია ძველი Atlas-ის ოთხ დამოუკიდებელ ასლზე. თითოეულში მხოლოდ ერთი ახალი Skill დაყენდა. განსხვავებული SKILL.md ფაილები ხის ჰეშშიც აისახება. ხელახალი უფასო შემოწმებისთვის გამოიყენეთ `python3 -I tools/check_native.py "$KERNEL" "$ATLAS_V5"`. ეს სკრიპტი CLI-ების ნაცვლად MCP-სა და პირდაპირი გზის შედეგებს ამოწმებს.
