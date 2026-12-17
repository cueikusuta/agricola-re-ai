import re

with open('src/cards/mod.rs', 'r') as f:
    content = f.read()

# Use regex to find and replace all conflict blocks
# Pattern: <<<<<<< HEAD\n(.*?)\n=======\n(.*?)\n>>>>>>> origin/main

def merge_conflict(match):
    head = match.group(1)
    main = match.group(2)
    # For cards/mod.rs, we want to keep BOTH: HEAD's AfterWorkerMatcherBakeBread + MAIN's all variants
    # The HEAD section is just the AfterWorkerMatcherBakeBread variant
    # The MAIN section is many variants
    # We need to combine them: HEAD first, then MAIN
    return head + '\n' + main

# Apply to all conflicts
new_content = re.sub(
    r'<<<<<<< HEAD\n(.*?)\n=======\n(.*?)\n>>>>>>> origin/main',
    merge_conflict,
    content,
    flags=re.DOTALL
)

# Check if any conflicts remain
if '<<<<<<< HEAD' in new_content:
    print("WARNING: Conflicts still remain!")
    idx = new_content.find('<<<<<<< HEAD')
    print(f"First remaining at: {idx}")
    print(repr(new_content[idx:idx+300]))
else:
    print("All conflicts resolved!")

with open('src/cards/mod.rs', 'w') as f:
    f.write(new_content)

print("Done")