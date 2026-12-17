#!/usr/bin/env python3
"""Extract card definitions from origin body and write merged band_c.rs."""

import subprocess
import re
import os

# Get HEAD version
result = subprocess.run(['git', 'show', 'HEAD:src/cards/band_c.rs'], 
                       capture_output=True, text=True, 
                       cwd=r'C:\Users\cue\AppData\Local\hermes\atelier\runtime\worktrees\agricola-re-ai\agricola-re-ai-wt-31')
head_content = result.stdout

# Get origin/main version
origin_path = os.path.join(os.environ.get('TEMP', 'C:\\temp'), 'origin_band_c.rs')
with open(origin_path, 'r') as f:
    origin_content = f.read()

# Find the two functions in HEAD
high_count_start = head_content.find('pub fn verified_band_c_high_count_cards')
regular_start = head_content.find('pub fn verified_band_c_cards()', high_count_start + 1)

# Find matching braces
def find_matching_brace(content, start):
    brace_count = 0
    in_function = False
    for i, ch in enumerate(content[start:], start):
        if ch == '{':
            brace_count += 1
            in_function = True
        elif ch == '}':
            brace_count -= 1
            if in_function and brace_count == 0:
                return i + 1
    return -1

high_count_end = find_matching_brace(head_content, high_count_start)
regular_end = find_matching_brace(head_content, regular_start)

# Extract full functions including signature
high_count_func = head_content[high_count_start:high_count_end]
regular_func = head_content[regular_start:regular_end]

# Extract origin function
origin_func_start = origin_content.find('pub fn verified_band_c_cards()')
origin_body_start = origin_content.find('{', origin_func_start) + 1
origin_body_end = find_matching_brace(origin_content, origin_func_start)
origin_body = origin_content[origin_body_start:origin_body_end-1]

# Parse card definitions from origin body - improved parser
def parse_vec_items(vec_content):
    """Parse items in a vec![...] at the top level."""
    items = []
    current = []
    brace_depth = 0
    bracket_depth = 0
    paren_depth = 0
    in_string = False
    string_char = None
    
    for i, ch in enumerate(vec_content):
        if in_string:
            current.append(ch)
            if ch == string_char and (i == 0 or vec_content[i-1] != '\\'):
                in_string = False
            continue
        
        if ch in ('"', "'"):
            in_string = True
            string_char = ch
            current.append(ch)
            continue
        
        if ch == '{':
            brace_depth += 1
        elif ch == '}':
            brace_depth -= 1
        elif ch == '[':
            bracket_depth += 1
        elif ch == ']':
            bracket_depth -= 1
        elif ch == '(':
            paren_depth += 1
        elif ch == ')':
            paren_depth -= 1
        elif ch == ',' and brace_depth == 0 and bracket_depth == 0 and paren_depth == 0:
            item = ''.join(current).strip()
            if item:
                items.append(item)
            current = []
            continue
        
        current.append(ch)
    
    item = ''.join(current).strip()
    if item:
        items.append(item)
    
    return items

# Extract the vec![...] content from origin body
vec_start = origin_body.find('vec![')
bracket_count = 0
vec_end = -1
for i, ch in enumerate(origin_body[vec_start:], vec_start):
    if ch == '[':
        bracket_count += 1
    elif ch == ']':
        bracket_count -= 1
        if bracket_count == 0:
            vec_end = i + 1
            break

vec_content = origin_body[vec_start+5:vec_end-1]
items = parse_vec_items(vec_content)
print(f"Found {len(items)} card definitions in origin")

# Extract card ID from each item - improved to handle both patterns
card_defs = {}
for item in items:
    # Pattern 1: card("CXXX", ...)
    id_match = re.search(r'card\(\s*"(C\d+)"', item)
    if not id_match:
        # Pattern 2: CardDefinition { ... id: "CXXX" ...
        id_match = re.search(r'id:\s*"(C\d+)"', item)
    if not id_match:
        # Pattern 3: id: "CXXX".to_owned()
        id_match = re.search(r'id:\s*"(C\d+)"\.to_owned\(\)', item)
    if id_match:
        card_id = id_match.group(1)
        card_defs[card_id] = item.strip()
    else:
        # Debug: print first 100 chars of items without ID
        pass

print(f"Parsed {len(card_defs)} cards with IDs")

# Cards we need from origin
high_count_needed = ['C158', 'C160']
regular_needed = ['C001', 'C003', 'C008', 'C009', 'C014', 'C029', 'C031', 'C039', 
                  'C044', 'C052', 'C082', 'C088', 'C109', 'C122', 'C126', 
                  'C128', 'C139', 'C144', 'C149', 'C151']

for cid in high_count_needed:
    if cid in card_defs:
        print(f"\n=== {cid} ===")
        print(card_defs[cid])
    else:
        print(f"\n=== {cid} NOT FOUND ===")

for cid in regular_needed:
    if cid in card_defs:
        print(f"\n=== {cid} ===")
        print(card_defs[cid])
    else:
        print(f"\n=== {cid} NOT FOUND ===")

# Save all card defs for reference
with open('origin_card_defs.txt', 'w') as f:
    for cid, defn in sorted(card_defs.items()):
        f.write(f"=== {cid} ===\n{defn}\n\n")
