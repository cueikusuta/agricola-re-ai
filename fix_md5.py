with open('docs/card-implementation-diff.md', 'r', encoding='utf-8') as f:
    lines = f.readlines()

# Process line by line to remove conflict markers
# Keep the "theirs" (origin/main) version
output = []
i = 0
while i < len(lines):
    line = lines[i]
    stripped = line.strip()
    if stripped == '<<<<<<< ours':
        # Skip ours section
        i += 1
        while i < len(lines) and lines[i].strip() != '=======':
            i += 1
        # Skip =======
        i += 1
        # Keep theirs section
        while i < len(lines) and lines[i].strip() != '>>>>>>> theirs':
            output.append(lines[i])
            i += 1
        # Skip >>>>>>> theirs
        i += 1
    else:
        output.append(line)
        i += 1

with open('docs/card-implementation-diff.md', 'w', encoding='utf-8') as f:
    f.writelines(output)
print('Done')