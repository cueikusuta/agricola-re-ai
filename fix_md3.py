with open('docs/card-implementation-diff.md', 'r', encoding='utf-8') as f:
    lines = f.readlines()

# Process line by line to remove conflict markers
output = []
i = 0
while i < len(lines):
    line = lines[i]
    if line.strip() == '<<<<<<< HEAD':
        # Skip until =======
        i += 1
        head_lines = []
        while i < len(lines) and lines[i].strip() != '=======':
            head_lines.append(lines[i])
            i += 1
        # Skip =======
        i += 1
        # Read origin/main lines until >>>>>>> origin/main
        main_lines = []
        while i < len(lines) and lines[i].strip() != '>>>>>>> origin/main':
            main_lines.append(lines[i])
            i += 1
        # Skip >>>>>>> origin/main
        i += 1
        # Use origin/main version (main_lines)
        output.extend(main_lines)
    else:
        output.append(line)
        i += 1

with open('docs/card-implementation-diff.md', 'w', encoding='utf-8') as f:
    f.writelines(output)
print('Done')