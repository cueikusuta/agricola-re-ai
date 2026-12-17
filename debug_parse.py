#!/usr/bin/env python3
"""Debug card parsing."""

import subprocess
import re
import os

# Get origin/main version
origin_path = os.path.join(os.environ.get('TEMP', 'C:\\temp'), 'origin_band_c.rs')
with open(origin_path, 'r') as f:
    origin_content = f.read()

# Extract origin function
origin_func_start = origin_content.find('pub fn verified_band_c_cards()')
origin_body_start = origin_content.find('{', origin_func_start) + 1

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

origin_body_end = find_matching_brace(origin_content, origin_func_start)
origin_body = origin_content[origin_body_start:origin_body_end-1]

# Parse card definitions from origin body
def parse_vec_items(vec_content):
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

# Debug: check each item for ID patterns
for i, item in enumerate(items):
    # Try multiple patterns
    patterns = [
        r'card\(\s*"(C\d+)"',
        r'id:\s*"(C\d+)"',
        r'id:\s*"(C\d+)"\.to_owned\(\)',
        r'"(C\d+)"',  # fallback - any CXXX quoted string
    ]
    found_id = None
    for pattern in patterns:
        match = re.search(pattern, item)
        if match:
            found_id = match.group(1)
            break
    
    if found_id:
        print(f"Item {i}: ID={found_id}, len={len(item)}")
    else:
        print(f"Item {i}: NO ID FOUND, first 200 chars: {item[:200]}")
