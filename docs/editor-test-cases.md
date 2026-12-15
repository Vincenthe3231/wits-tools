# WITS Tools editor test cases

## Visual Editor

### VE-001 Create and reopen offline

- **Priority** P0
- **Area** First use
- **Environment** Isolated

**Setup and test data**

Fresh Windows test profile, packaged WITS Tools, network disconnected, empty writable folder.

**Steps**

1. Launch as a standard user and choose Editor \> New file \> Visual Editor.
2. Type FIRST, start a blank line and use / to insert a Checklist with Done checked and Next unchecked, then save as First.witsdoc.
3. Quit fully, relaunch and open First.witsdoc from Recent.

**Expected result**

The editor works without setup or sign-in. FIRST and both checkbox states return. No draft prompt appears after the successful save.

### VE-002 First save without a suffix

- **Priority** P0
- **Area** First use
- **Environment** Desktop

**Setup and test data**

New Visual document containing Café 東京. Empty test folder.

**Steps**

1. Press Ctrl+S and enter Notes without an extension.
2. Append END, press Ctrl+S again and reopen the file.

**Expected result**

Only Notes.witsdoc exists. Its name matches the toolbar. Both markers appear once and the second save uses the same path.

### VE-003 Save an empty document

- **Priority** P1
- **Area** File actions
- **Environment** Desktop

**Setup and test data**

Fresh blank Visual session and empty folder.

**Steps**

1. Choose Save and name it Blank.witsdoc.
2. Open Blank.witsdoc, type Start, save and reopen.

**Expected result**

The empty file opens as an editable blank document. The second open shows only Start.

### VE-004 Fork a working copy

- **Priority** P0
- **Area** File actions
- **Environment** Desktop

**Setup and test data**

A.witsdoc contains BASE. Folder B is empty.

**Steps**

1. Append COPY and use Ctrl+Shift+S to save B/Copy.witsdoc.
2. Append LATER and press Ctrl+S.
3. Open both paths separately.

**Expected result**

A.witsdoc still contains only BASE. Copy.witsdoc contains BASE, COPY and LATER in order. Each shortcut opens its own file.

### VE-005 Cancel the first save

- **Priority** P0
- **Area** File actions
- **Environment** Isolated

**Setup and test data**

Unsaved Visual document containing HOLD. Use an isolated profile.

**Steps**

1. Press Ctrl+S and cancel the picker.
2. Check the toolbar and Recent, then retry Save as Held.witsdoc and reopen.

**Expected result**

Cancellation produces no failure or success alert, new file or shortcut. HOLD remains unsaved until retry and appears in Held.witsdoc.

### VE-006 Cancel a replacement

- **Priority** P0
- **Area** File actions
- **Environment** Desktop

**Setup and test data**

A.witsdoc is saved with BASE. Append a new paragraph KEEP.

**Steps**

1. Press Ctrl+N and choose Cancel.
2. Repeat using Escape, then save and reopen A.witsdoc.

**Expected result**

Both dismissals return to A.witsdoc without clearing KEEP. The final file contains BASE and KEEP once each.

### VE-007 Cancel Save inside New

- **Priority** P0
- **Area** File actions
- **Environment** Desktop

**Setup and test data**

Untitled Visual document containing HOLD.

**Steps**

1. Choose New, choose Save and cancel the destination picker.
2. Return to the editor and append MORE.
3. Save as Keep.witsdoc and reopen.

**Expected result**

New stops when the picker closes. Keep.witsdoc contains both HOLD and MORE. No blank document replaces the draft.

### VE-008 Save before opening another file

- **Priority** P0
- **Area** File actions
- **Environment** Desktop

**Setup and test data**

Saved A.witsdoc and B.witsdoc contain A1 and B1. Append A2 to A.witsdoc.

**Steps**

1. Press Ctrl+O, select B.witsdoc and choose Save for A.witsdoc.
2. Press Undo in B.witsdoc and inspect both files.

**Expected result**

B.witsdoc opens with B1 only and cannot undo edits from A.witsdoc. A.witsdoc contains A1 and A2.

### VE-009 Discard before starting fresh

- **Priority** P0
- **Area** File actions
- **Environment** Isolated

**Setup and test data**

In a disposable profile open A.witsdoc containing BASE. Add DROP and wait for a draft write.

**Steps**

1. Choose New and Discard.
2. Try Undo in the blank file. Quit and relaunch, then open A.witsdoc.

**Expected result**

The blank document cannot recover DROP. A.witsdoc contains only BASE and the discarded draft does not reappear.

### VE-010 Cancel Open and Save As

- **Priority** P1
- **Area** File actions
- **Environment** Desktop

**Setup and test data**

A.witsdoc is saved and unchanged.

**Steps**

1. Cancel Open, then cancel Save As.
2. Type STILL HERE, save and inspect A.witsdoc and Recent.

**Expected result**

Both cancellations are silent. A.witsdoc remains the active path with one shortcut and receives STILL HERE.

### VE-011 Detect an equal-length edit

- **Priority** P0
- **Area** Conflict
- **Environment** Desktop

**Setup and test data**

Open test file A.witsdoc containing AAA. Make a local edit LOCAL.

**Steps**

1. In another editor replace AAA on disk with BBB while keeping the format valid and byte count equal.
2. Press Save, then try Save As to A.witsdoc itself.
3. Save As to Fork.witsdoc and reopen both files.

**Expected result**

Both same-path writes stop with a conflict and offer Save As. A.witsdoc keeps BBB. Fork.witsdoc has AAA and LOCAL. The conflict clears on success.

### VE-012 Move the original during editing

- **Priority** P0
- **Area** Conflict
- **Environment** Isolated

**Setup and test data**

Open a disposable A.witsdoc and append LOCAL.

**Steps**

1. Rename the original to Moved.witsdoc in Explorer.
2. Press Ctrl+S, then Save As to New.witsdoc.
3. Compare both files.

**Expected result**

The missing original triggers a warning. No silent recreation occurs. Moved.witsdoc is unchanged and New.witsdoc contains LOCAL.

### VE-013 Change only the timestamp

- **Priority** P1
- **Area** Conflict
- **Environment** Desktop

**Setup and test data**

A.witsdoc is open with an unsaved marker NEW. Record the file hash.

**Steps**

1. Update only the test file’s modified time and verify the hash is identical.
2. Save normally and reopen.

**Expected result**

Identical original bytes allow Save. NEW is present once with no false conflict.

### VE-014 Destination denies writes

- **Priority** P0
- **Area** Write failure
- **Environment** Isolated

**Setup and test data**

Open A.witsdoc in a disposable folder and append LOCAL. Keep a second folder writable.

**Steps**

1. Remove create permission in the test folder after opening A.witsdoc.
2. Choose Save. Check the original bytes and status.
3. Save As to the writable folder and restore permissions.

**Expected result**

One actionable error appears without raw system diagnostics. The original is intact, LOCAL remains editable and the retry saves it.

### VE-015 Insufficient space during replacement

- **Priority** P0
- **Area** Write failure
- **Environment** Isolated

**Setup and test data**

Use a disposable quota-limited volume with A.witsdoc and a separate writable recovery location. Record A.witsdoc hash.

**Steps**

1. Append 256 KiB of text and leave less than 16 KiB free on the test volume.
2. Save, compare A.witsdoc to its original hash, then increase the quota and retry.
3. Reopen A.witsdoc.

**Expected result**

The failed write preserves the hash and unsaved buffer. No success appears early. The retry stores the full addition.

### VE-016 Save fails during replacement

- **Priority** P0
- **Area** Write failure
- **Environment** Isolated

**Setup and test data**

A.witsdoc and B.witsdoc are test files. Open A.witsdoc, append KEEP and deny writes to its folder.

**Steps**

1. Request Open for B.witsdoc and choose Save for A.witsdoc when prompted.
2. Dismiss the error and save A.witsdoc under a new writable path.

**Expected result**

The failed save halts replacement. KEEP survives in the new copy. A.witsdoc and B.witsdoc stay unchanged.

### VE-017 Recover a new draft after a crash

- **Priority** P0
- **Area** Recovery
- **Environment** Isolated

**Setup and test data**

Disposable Windows profile. Monitor %APPDATA%\\com.user.wits-tools\\visual-editor-draft.json for completed writes.

**Steps**

1. Create an untitled document and enter SNAP-1, then SNAP-2 on a new line.
2. Wait for both markers in the draft, end only the test app process, relaunch and enter Visual Editor.
3. Restore, save, quit and reopen.

**Expected result**

Both lines return in order as unsaved work. First save asks for a path. The saved copy opens without another prompt.

### VE-018 Keep the last complete snapshot

- **Priority** P0
- **Area** Recovery
- **Environment** Instrumented

**Setup and test data**

Isolated process with a draft containing ONE. A test double holds the next draft write before it reaches disk.

**Steps**

1. Append TWO and wait for the held write.
2. Terminate the test process, relaunch and Restore.
3. Edit and save the recovered document.

**Expected result**

The last committed snapshot contains ONE. No partial TWO or damaged content appears. Recovery allows normal saving.

### VE-019 Recover against a changed original

- **Priority** P0
- **Area** Recovery
- **Environment** Isolated

**Setup and test data**

A.witsdoc has BASE. Append LOCAL and confirm the draft contains LOCAL in a test profile.

**Steps**

1. End the test process and change the saved text to OTHER externally.
2. Relaunch, Restore and choose Save.
3. Save As to Rescued.witsdoc.

**Expected result**

Recovery retains the original file identity. Save detects the change. A.witsdoc keeps OTHER and Rescued.witsdoc keeps BASE with LOCAL.

### VE-020 Decline an old draft

- **Priority** P0
- **Area** Recovery
- **Environment** Isolated

**Setup and test data**

Use a disposable profile with a saved A.witsdoc and a crash draft containing DROP.

**Steps**

1. Enter Visual Editor and choose the draft discard option.
2. Quit, relaunch and open A.witsdoc.

**Expected result**

No later prompt offers DROP. The saved version of A.witsdoc remains unchanged and editable.

### VE-021 Order delayed writes and clearing

- **Priority** P0
- **Area** Recovery
- **Environment** Instrumented

**Setup and test data**

In a test build, hold the first visual-editor-draft.json write before completion. Use saved A.witsdoc.

**Steps**

1. Append ONE, wait 700 ms, append TWO and wait 700 ms.
2. Request Save, release the held write and wait for all writes.
3. Quit, relaunch and open A.witsdoc.

**Expected result**

A.witsdoc contains ONE and TWO in order. No delayed write brings back a stale prompt or overwrites the new revision.

### VE-022 Suppress repeat outage notices

- **Priority** P1
- **Area** Recovery
- **Environment** Instrumented

**Setup and test data**

In a test build simulate failed writes to visual-editor-draft.json while document saves remain available.

**Steps**

1. Make three edits one second apart. Count alerts.
2. Allow writes, edit and wait for success. Fail the next write and edit again.
3. Restore writes and save.

**Expected result**

The first outage produces one warning and a persistent status. Success clears the status. The second outage produces exactly one new warning.

### VE-023 Handle a damaged draft

- **Priority** P0
- **Area** Recovery
- **Environment** Isolated

**Setup and test data**

With the test app closed, put an incomplete JSON object in %APPDATA%\\com.user.wits-tools\\visual-editor-draft.json in an isolated profile. Keep a valid A.witsdoc.

**Steps**

1. Launch Visual Editor and inspect the recovery notice.
2. Open A.witsdoc and save a copy under a new name.

**Expected result**

A readable warning replaces a crash or endless prompt. No damaged content enters A.witsdoc. Opening and saving valid work still succeeds.

### VE-024 Repeat commands during Save

- **Priority** P0
- **Area** Concurrency
- **Environment** Instrumented

**Setup and test data**

Test build with native Save delayed by three seconds. A.witsdoc contains an unsaved marker RACE.

**Steps**

1. Press Ctrl+S ten times during the delay, then Ctrl+N and Ctrl+O.
2. Release Save, append AFTER, save again and reopen.

**Expected result**

Only one initial write completes. No queued picker or reset replaces A.witsdoc. RACE and AFTER each appear once.

### VE-025 Quit while a write is pending

- **Priority** P0
- **Area** Concurrency
- **Environment** Instrumented

**Setup and test data**

Use an isolated test instance with Save paused before file replacement. Append END to A.witsdoc.

**Steps**

1. Start Save, request Quit twice and inspect the file before releasing Save.
2. Resume the write, wait for completion, quit and reopen.

**Expected result**

The app remains open while busy. A.witsdoc stays complete before replacement and contains END afterward. No duplicate close prompt or stale draft remains.

### VE-026 Resume and undo a suspended edit

- **Priority** P1
- **Area** Navigation
- **Environment** Desktop

**Setup and test data**

A.witsdoc contains BASE. Create a separate paragraph EXTRA and wait one second.

**Steps**

1. Go to the dashboard, return to Editor and choose Resume Visual.
2. Undo the last edit, redo it, then save and reopen.

**Expected result**

The live document resumes with EXTRA. Undo removes the edit and redo restores it exactly once. The file retains the result.

### VE-027 Complete a save without a mouse

- **Priority** P1
- **Area** Keyboard
- **Environment** Desktop

**Setup and test data**

Start on Editor home in the packaged app with keyboard focus visible.

**Steps**

1. Use Tab and Enter to create a new Visual document.
2. Type KEY, press Ctrl+S and save from the keyboard.
3. Press Ctrl+N, then Ctrl+O and reopen the saved file.

**Expected result**

Focus reaches each required action, native dialogs return control and KEY is present. No unrelated editor responds.

### VE-028 Use menus in a small window

- **Priority** P1
- **Area** Layout
- **Environment** Desktop

**Setup and test data**

Visual document with text at the bottom of an 800 × 600 window at 150Visual Editor Windows scaling.

**Steps**

1. Open the slash menu near the lower edge and navigate results with arrows.
2. Resize the window, close the menu and open Save As.
3. Cancel and type END.

**Expected result**

The highlighted choice stays reachable. Cancel returns to an editable page with no stranded overlay. END appears at the intended position.

### VE-029 Commit and cancel IME text

- **Priority** P1
- **Area** Input
- **Environment** Desktop

**Setup and test data**

Enable a Japanese IME in Visual Editor. Start with Left and Right on separate lines.

**Steps**

1. Compose 東京 after Left and confirm the candidate with Enter.
2. Start another composition and cancel it with Escape.
3. Add café and 👩🏽‍💻, save and reopen.

**Expected result**

東京 occurs once with no extra block. The cancelled candidate is absent. Accents, emoji and Right remain intact.

### VE-030 Limit formatting to the selection

- **Priority** P1
- **Area** Editing
- **Environment** Desktop

**Setup and test data**

In Visual Editor type alpha beta gamma.

**Steps**

1. Make beta bold and italic. Remove italic, then apply Inline code to gamma.
2. Save and reopen. Select each word and check its formatting.

**Expected result**

The word alpha is plain, beta is bold only and gamma is inline code. Spaces and text order are unchanged.

### VE-031 Reject an unsupported link and recover

- **Priority** P1
- **Area** Editing
- **Environment** Desktop

**Setup and test data**

In Visual Editor select the word Docs between two plain words.

**Steps**

1. Choose Link, enter ftp://example.org and apply.
2. Correct it to https://example.org, apply and reopen the file after saving.
3. Clear the URL and apply again.

**Expected result**

The first URL produces guidance with the text intact. Only Docs links to the corrected URL. Clearing it removes the link and retains Docs.

### VE-032 Move a complete heading section

- **Priority** P1
- **Area** Editing
- **Environment** Desktop

**Setup and test data**

In Visual Editor create H2 Build with body A, H3 Compile and a list, then H2 Ship with body B.

**Steps**

1. Use Block actions to move Build below Ship.
2. Undo and redo the move, then save and reopen.

**Expected result**

Ship and B come first. Build, A, Compile and the list move as one section. Undo restores the original order.

### VE-033 Reject a drop inside a section

- **Priority** P1
- **Area** Editing
- **Environment** Desktop

**Setup and test data**

In Visual Editor create H2 Parent, H3 Child, body KEEP and a peer H2 End.

**Steps**

1. Drag Parent by its handle and try dropping it inside Child.
2. Release, append OK to End, save and reopen.

**Expected result**

The invalid move leaves the tree intact. No duplicate or missing heading appears. End accepts OK.

### VE-034 Change syntax highlighting without changing code

- **Priority** P1
- **Area** Code
- **Environment** Desktop

**Setup and test data**

In Visual Editor insert a Code block. Enter PORT=3000 and NAME="A#B" on separate lines.

**Steps**

1. Name the block Config. Switch rapidly from JavaScript to YAML to dotenv, then Plain text.
2. Collapse and expand, choose Copy and paste into a plain text editor.
3. Save and reopen.

**Expected result**

The final language shows plain text without stale colors. The copied text contains the two original lines only. Config and the code survive reopening.

### VE-035 Accept the image size boundary

- **Priority** P1
- **Area** Images
- **Environment** Desktop

**Setup and test data**

Use a valid, decodable PNG of exactly 16,777,216 bytes in a fresh document in Visual Editor.

**Steps**

1. Insert the PNG using the gutter + \> Image picker.
2. Save, fully quit, reopen and inspect the image.

**Expected result**

One intact image appears before and after reopening. The limit allows exactly 16 MiB.

### VE-036 Reject an oversized selection atomically

- **Priority** P0
- **Area** Images
- **Environment** Desktop

**Setup and test data**

In Visual Editor put the caret on a blank line between paragraphs LEFT and RIGHT. Prepare a small PNG and a valid PNG of 16,777,217 bytes.

**Steps**

1. Select both together using the gutter + \> Image picker.
2. Check the text and retry with the small PNG alone.
3. Save and reopen.

**Expected result**

One size error appears on the first attempt. Neither image enters the document until retry. The saved file contains just the small image between the markers.

### VE-037 Sustain one hour of editing

- **Priority** P1
- **Area** Stability
- **Environment** Isolated

**Setup and test data**

Disposable A.witsdoc in Visual Editor. Record app and WebView memory after warm-up. Use a one-minute timer.

**Steps**

1. For 60 rounds append a paragraph numbered 01 through 60, bold its number, undo and redo the formatting.
2. Every fifth round save, visit the dashboard and resume. Log memory every ten rounds.
3. Quit, reopen and count the paragraphs.

**Expected result**

All 60 numbers occur once in order and remain bold. All 12 saves complete. No crash or duplicated command occurs. Each interaction responds within 10 seconds. Flag three consecutive increases above 20% in idle memory for investigation.

### VE-038 Keep work after a cancelled save and crash

- **Priority** P0
- **Area** Recovery
- **Environment** Isolated

**Setup and test data**

Disposable profile, new Visual document containing ONLY-COPY. No previous draft exists.

**Steps**

1. Press Ctrl+S immediately. Cancel the picker, end only the test process and reopen Visual Editor.
2. Choose Restore and save to Recovered.witsdoc.

**Expected result**

The pre-save snapshot restores ONLY-COPY even though the picker was cancelled. The saved result reopens normally.

### VE-039 Interrupt an existing file replacement

- **Priority** P0
- **Area** Atomic save
- **Environment** Instrumented

**Setup and test data**

Use a disposable debug build. Open A.witsdoc with OLD, record the hash and change OLD to NEW. Break after syncing the staged .witsdoc file and before its final rename.

**Steps**

1. Save and end the test process at the breakpoint.
2. Check A.witsdoc before relaunch. Restore the draft and save again.

**Expected result**

The on-disk hash still matches OLD. The complete NEW revision is recoverable. Retrying saves NEW without an empty or partially written file.

### VE-040 Decline an overwrite

- **Priority** P0
- **Area** File actions
- **Environment** Desktop

**Setup and test data**

A.witsdoc contains A, B.witsdoc contains B. Append NEW to A.witsdoc.

**Steps**

1. Choose Save As and select existing B.witsdoc. Decline replacement and dismiss the picker.
2. Press Ctrl+S and reopen both files.

**Expected result**

B.witsdoc keeps B. A.witsdoc receives NEW. No false success appears when replacement is declined.

### VE-041 Indent a single paragraph

- **Priority** P1
- **Area** Editing
- **Environment** Desktop

**Setup and test data**

In Visual Editor create three top-level paragraphs One, Two and Three.

**Steps**

1. Place the caret in Two. Press Tab twice, then Shift+Tab once.
2. Save and reopen. Inspect the leading characters, then outdent again.

**Expected result**

Only Two has one pair of U+00A0 spaces. The last outdent removes the pair without merging paragraphs or entering code.

### VE-042 Duplicate and remove a block

- **Priority** P1
- **Area** Editing
- **Environment** Desktop

**Setup and test data**

In Visual Editor type paragraphs A, B and C.

**Steps**

1. Use Block actions to duplicate B. Rename the copy B2.
2. Delete the original B, undo once and save. Reopen.

**Expected result**

The result reads A, B, B2, C in order. Editing the copy did not change B. Undo restores only the deleted block.

### VE-043 Paste plain text and undo as one action

- **Priority** P1
- **Area** Input
- **Environment** Desktop

**Setup and test data**

In Visual Editor select REPLACE between LEFT and RIGHT. The clipboard has plain text only, with 100 numbered lines from 001 to 100.

**Steps**

1. Paste, undo once, redo and save. Reopen the document.
2. Inspect both boundary words and count the numbered lines.

**Expected result**

Undo restores REPLACE. After redo and reopen, all 100 lines occur once in order between LEFT and RIGHT. No image error appears.

### VE-044 Deliver a self-contained file

- **Priority** P0
- **Area** Portability
- **Environment** Desktop

**Setup and test data**

Two clean Windows profiles with WITS Tools installed. Prepare a local PNG.

**Steps**

1. In Visual Editor add a checked item, table with value 42, PNG and Board with note Send.
2. Save as Handoff.witsdoc. Copy only that file into the second profile and open it offline.
3. Change Send to Sent and 42 to 43, save and reopen.

**Expected result**

All four elements survive transfer without cached assets. The recipient can edit the table and Board. The original remains unchanged.

### VE-045 Insert with slash and gutter

- **Chromium automation** Partial. Covers steps 1 and 2 and checks the resulting block order before saving.
- **Priority** P1
- **Area** Block menu
- **Environment** Desktop

**Setup and test data**

Visual document with Intro, a blank line and End.

**Steps**

1. On the blank line type /hea, choose Heading 2 with arrows and Enter, then type Topic.
2. Use the gutter + beside Topic, search Quote and insert it. Type Details.
3. Save and reopen.

**Expected result**

Intro, H2 Topic, quoted Details and End appear in order. No query text, extra empty heading or altered source block remains.

### VE-046 Cancel unmatched commands

- **Priority** P1
- **Area** Block menu
- **Environment** Desktop

**Setup and test data**

Empty Visual paragraph.

**Steps**

1. Type /zzzz and press Escape. On a new line type / and press Enter.
2. Type data/path and reopen the gutter menu, then cancel it.

**Expected result**

Each literal string remains intact. Enter after the bare slash creates a new paragraph. No block is inserted by cancellation or an inline slash.

### VE-047 Change block types and undo

- **Priority** P1
- **Area** Lists
- **Environment** Desktop

**Setup and test data**

Three plain paragraphs A, B and C.

**Steps**

1. Use Block actions \> Turn Into to convert B to a bullet list. Undo, then convert B to a numbered list.
2. Add a second item and undo the addition. Save and reopen.

**Expected result**

A and C stay plain. B is the sole numbered entry. Undo affects only the last list change.

### VE-048 Fold a nested section

- **Priority** P1
- **Area** Headings
- **Environment** Desktop

**Setup and test data**

H1 A contains H2 B with body CHILD and H2 C with body PEER. H1 D follows.

**Steps**

1. Fold B, then A. Expand A, then expand B if folded.
2. Edit CHILD and save. Reopen and expand all headings.

**Expected result**

Folding B hides CHILD only. Folding A leaves D visible. Expansion reveals CHILD and PEER once, with the edit retained after reopening.

### VE-049 Navigate and edit the starter table

- **Priority** P1
- **Area** Tables
- **Environment** Desktop

**Setup and test data**

Blank line between Intro and End.

**Steps**

1. Insert Table. Enter Item, Qty, Pen and 2 using Tab between cells.
2. Press Shift+Tab from 2 and change Pen to Ink.
3. Save and reopen.

**Expected result**

One header row and one body row contain Item, Qty, Ink and 2 in row order. Focus moves back one cell and both surrounding paragraphs remain.

### VE-050 Insert and remove interior cells by row and column

- **Priority** P1
- **Area** Tables
- **Environment** Desktop

**Setup and test data**

Two-column table with headers ID and Value and row A, 10.

**Steps**

1. From the first header add a column, then add a row below the header and enter B, X, 20.
2. Delete that row and the inserted column.
3. Undo both deletions, redo both and reopen after saving.

**Expected result**

The inserted column lies between ID and Value. Undo restores B, X, 20. The final table contains only the original two columns and two rows.

### VE-051 Distinguish text deletion from table deletion

- **Priority** P0
- **Area** Tables
- **Environment** Desktop

**Setup and test data**

Table between BEFORE and AFTER. Populate two cells with AB and KEEP.

**Steps**

1. Select B inside AB and press Delete.
2. Choose Delete table from the table menu and undo once.
3. Save and reopen.

**Expected result**

Text deletion leaves A and KEEP in their cells. The menu removes only the table. One Undo restores the table with A and KEEP.

### VE-052 Remove a table at an empty boundary

- **Priority** P1
- **Area** Tables
- **Environment** Desktop

**Setup and test data**

Insert a table containing KEY followed immediately by a blank paragraph and END.

**Steps**

1. Press Backspace at the start of the empty paragraph.
2. Undo, then type a slash in an empty table cell and press Escape.

**Expected result**

The first action removes just the adjacent table. Undo restores KEY. A slash inside a cell cannot insert a nested Board or table. END is preserved.

### VE-053 Edit the last remaining cell

- **Priority** P1
- **Area** Tables
- **Environment** Desktop

**Setup and test data**

Insert a starter table and remove one row and one column. Enter LAST.

**Steps**

1. Use Add row and Add column from the remaining cell.
2. Type NEW into the opposite corner and reopen after saving.

**Expected result**

A usable two-by-two grid returns. LAST and NEW occupy opposite corners. No malformed or inaccessible cell remains.

### VE-054 Embed all supported formats

- **Priority** P0
- **Area** Images
- **Environment** Desktop

**Setup and test data**

Four identifiable small images in PNG, JPEG, GIF and WebP formats.

**Steps**

1. On a blank line use + and Image to select all four.
2. Save, move the source images out of reach, then reopen the document.

**Expected result**

Four images render in import order. Each saved image uses an embedded data URL. No external folder is required.

### VE-055 Reject an image with mismatched contents

- **Priority** P0
- **Area** Images
- **Environment** Desktop

**Setup and test data**

A test JPEG renamed to Bad.png and a valid Good.png. Start with KEEP.

**Steps**

1. Use + and Image to choose Bad.png. Inspect the document.
2. Repeat with Good.png and save.

**Expected result**

The mismatch produces one image error. KEEP remains intact. Only Good.png is embedded and the picker remains usable.

### VE-056 Paste a bitmap and undo

- **Priority** P1
- **Area** Images
- **Environment** Desktop

**Setup and test data**

Windows clipboard contains a small screenshot. Document has paragraphs A and B.

**Steps**

1. Paste on a blank line between A and B. Undo and redo.
2. Save and open in a fresh profile.

**Expected result**

The bitmap appears once between A and B. Undo removes only the bitmap. Redo and reopen restore it without the original clipboard.

### VE-057 Reject a corrupt envelope

- **Priority** P0
- **Area** Validation
- **Environment** Desktop

**Setup and test data**

Open a test document with unsaved KEEP. Prepare Broken.witsdoc containing just an opening brace.

**Steps**

1. Choose Open and select Broken.witsdoc.
2. After the notification save the current work to Safe.witsdoc and reopen.

**Expected result**

A damaged-file message appears before any replacement. No blank surface or parser diagnostic appears. Safe.witsdoc contains KEEP.

### VE-058 Reject a future format version

- **Priority** P0
- **Area** Validation
- **Environment** Isolated

**Setup and test data**

Save a valid document. In a disposable copy change only the top-level version from 1 to 2.

**Steps**

1. Open the copy with Editor \> Open file.
2. Check its bytes, then open the unmodified original.

**Expected result**

The app reports an unsupported or damaged file, leaves the copy untouched and opens the original normally.

### VE-059 Reject a broken document tree

- **Priority** P0
- **Area** Validation
- **Environment** Desktop

**Setup and test data**

Make a copy of a Visual file with a paragraph. Replace that paragraph’s type in JSON with unknownBlock.

**Steps**

1. With unsaved KEEP open, try to open the copy.
2. Save the still-active document under a new name.

**Expected result**

Schema validation stops the replacement. No unknown block is silently dropped. KEEP survives in the saved copy.

### VE-060 Reject a nonportable image

- **Priority** P0
- **Area** Validation
- **Environment** Desktop

**Setup and test data**

Save a Visual document with an embedded PNG. In a copy replace its image src with ./missing.png.

**Steps**

1. Open the modified copy, then open and edit the original.

**Expected result**

The invalid document is refused without adopting partial text or requesting the external image. The original image still renders.

### VE-061 Open a legacy code block

- **Priority** P1
- **Area** Compatibility
- **Environment** Desktop

**Setup and test data**

Save a code block containing print(7). Remove the title attribute from its JSON in a version 1 copy.

**Steps**

1. Open that copy, add caption Example, set Python and save.
2. Reopen and copy the code.

**Expected result**

The legacy block opens without a caption. The new caption and language persist. Copy returns print(7) alone.

### VE-062 Read exactly 64 MiB

- **Priority** P0
- **Area** File limits
- **Environment** Desktop

**Setup and test data**

Pad a valid small UTF-8 .witsdoc with trailing ASCII spaces outside its JSON to exactly 67,108,864 bytes. Include text EDGE.

**Steps**

1. Open it, append OK and save a new copy.
2. Reopen the copy.

**Expected result**

EDGE is readable at the boundary. The resaved document contains EDGE and OK and remains valid without the padding.

### VE-063 Reject one byte beyond 64 MiB

- **Priority** P0
- **Area** File limits
- **Environment** Desktop

**Setup and test data**

Pad valid .witsdoc JSON with trailing spaces to 67,108,865 bytes. Keep a small unsaved document open.

**Steps**

1. Attempt Open on the large file, then save the existing document elsewhere.

**Expected result**

A 64 MiB limit notice appears. No partial document replaces the current one and the smaller save succeeds.

### VE-064 Exceed 64 MiB through embedded images

- **Priority** P0
- **Area** File limits
- **Environment** Desktop

**Setup and test data**

Saved small file with BASE and four distinct decodable PNGs of 13 MiB each. Record the original hash.

**Steps**

1. Insert all four and Save. Inspect the original and recovery status.
2. Remove one image, wait for recovery to succeed and retry Save.
3. Reopen the result.

**Expected result**

The encoded document over 64 MiB cannot overwrite BASE. Recovery failure is visible. After reducing size, three images and BASE reopen correctly.

### VE-065 Crash on first save before commit

- **Priority** P0
- **Area** Recovery
- **Environment** Instrumented

**Setup and test data**

Isolated test build with a breakpoint after recording pending\_target but before the first file write. Enter PENDING.

**Steps**

1. Save as First.witsdoc. At the breakpoint end the test process.
2. Relaunch, Restore and save to Recovered.witsdoc.

**Expected result**

There is no partial First.witsdoc. The draft remains available and Recovered.witsdoc contains PENDING.

### VE-066 Crash after Save As commits

- **Priority** P0
- **Area** Recovery
- **Environment** Instrumented

**Setup and test data**

Isolated test build. Original.witsdoc contains BASE. Append COPY.

**Steps**

1. Save As to New.witsdoc. Halt after the native write succeeds and before the frontend clears the draft.
2. End the test process, restart and open New.witsdoc.

**Expected result**

The committed target suppresses the stale restore prompt. New.witsdoc contains BASE and COPY. Original.witsdoc still contains BASE alone.

### VE-067 Create three distinct starters

- **Priority** P0
- **Area** Board
- **Environment** Desktop

**Setup and test data**

A new Visual document with three blank insertion points.

**Steps**

1. Insert Board using /board, add a sticky note A and go Back to document.
2. Insert Mind map and name its root B. Insert Flowchart and name its start C.
3. Reopen each inline preview after saving.

**Expected result**

The blank Board starts empty. Each other starter has its own editable initial node. All three previews show the correct content and open independently.

### VE-068 Commit and cancel label edits

- **Priority** P1
- **Area** Board
- **Environment** Desktop

**Setup and test data**

Board with a sticky note marked OLD.

**Steps**

1. Double-click it, enter First, use Shift+Enter for Second and press Enter.
2. Select it through Objects, press F2, replace the label with DROP and press Escape.
3. Go back, save and reopen the Board.

**Expected result**

The accepted two-line label survives. DROP is absent. Editing ends without adding a second note or triggering a document action.

### VE-069 Save during in-place editing

- **Priority** P0
- **Area** Board
- **Environment** Desktop

**Setup and test data**

Saved Visual file with an open Board and note A.

**Steps**

1. Edit A with F2 and type IN PROGRESS without pressing Enter.
2. Press Ctrl+S, wait for the save and reopen the document and Board.

**Expected result**

The saved label is IN PROGRESS. The inline preview agrees and the active text edit commits only once.

### VE-070 Pan, zoom and select by intersection

- **Priority** P1
- **Area** Board
- **Environment** Desktop

**Setup and test data**

Three separated freeform objects A, B and C. Record their starting positions.

**Steps**

1. Right-drag to pan, then Ctrl+scroll above B and use Fit.
2. Drag a selection box touching A and B while excluding C. Drag A to move the selection.
3. Undo the move.

**Expected result**

Pan and zoom leave object coordinates unchanged. A and B move by the same offset, C stays put and Undo restores the group.

### VE-071 Use the keyboard to resize and move

- **Priority** P1
- **Area** Board
- **Environment** Desktop

**Setup and test data**

Flowchart with a process and a separate text label.

**Steps**

1. Select the process through Objects, focus the canvas and press Right twice.
2. Use Ctrl+Shift+Right to widen it. Drag its lower outline to change height.
3. Save and reopen.

**Expected result**

Only the selected process moves and changes dimensions. The text label remains fixed. Position and both dimensions persist.

### VE-072 Duplicate instead of linking by click

- **Priority** P1
- **Area** Board
- **Environment** Desktop

**Setup and test data**

Board with one process P.

**Steps**

1. Click one node arrow once, rename the copy Q and count nodes.
2. Drag another arrow from P onto Q. Move Q and reopen after saving.

**Expected result**

Clicking creates one duplicate. Dragging to Q adds a connector without a third node. The connector follows Q and remains attached.

### VE-073 Keep endpoints attached through resize

- **Priority** P0
- **Area** Connectors
- **Environment** Desktop

**Setup and test data**

Two flowchart shapes A and B.

**Steps**

1. Connect A’s right midpoint to B’s top midpoint. Move B to the other side of A and resize both.
2. Save, reopen, then move A once more.

**Expected result**

The line remains attached to the chosen sides before and after reopening. No endpoint drifts or jumps to another shape.

### VE-074 Reconnect and route around an obstacle

- **Priority** P1
- **Area** Connectors
- **Environment** Desktop

**Setup and test data**

Flowchart with A linked to B, a third shape C and a process between A and C.

**Steps**

1. Drag the destination to C. Choose an elbow connector and enlarge the obstacle.
2. Use Route to add and move a bend. Save and reopen, then restore automatic routing.

**Expected result**

The endpoint follows C only. The automatic path avoids the obstacle. The manual bend persists until reset and reset leaves both endpoints attached.

### VE-075 Preserve free and attached ends

- **Priority** P1
- **Area** Connectors
- **Environment** Desktop

**Setup and test data**

Board with a process and free canvas space.

**Steps**

1. Draw a line from the process to empty space. Cycle through Line, Line connector, Elbow connector and Curve connector.
2. Save, reopen and move the process.

**Expected result**

Each style keeps one free endpoint fixed. Only the attached endpoint moves. The final curve style survives reopening.

### VE-076 Delete a node with incident links

- **Priority** P0
- **Area** Connectors
- **Environment** Desktop

**Setup and test data**

Board with A linked to B, B linked to C and A linked directly to C.

**Steps**

1. Delete B and inspect the remaining graph.
2. Undo, redo, save and reopen.

**Expected result**

Deletion removes B and its two incident links only. Undo restores all three links. The final graph has A, C and one valid connection.

### VE-077 Isolate Board and prose history

- **Priority** P0
- **Area** Board history
- **Environment** Desktop

**Setup and test data**

Document with Boards A and B, each containing one named note, and the paragraph KEEP.

**Steps**

1. Move A’s note, return and edit B’s note. Undo inside B, redo with Ctrl+Y and return to A.
2. Undo inside A, redo with Ctrl+Shift+Z, then make a new move after Undo.
3. Reopen both Boards.

**Expected result**

Each undo affects only its Board. The new move invalidates the old redo branch. KEEP and B’s redone label survive.

### VE-078 Build a hierarchy from the keyboard

- **Priority** P1
- **Area** Mind maps
- **Environment** Desktop

**Setup and test data**

Mind map with committed root R. Select R with the canvas focused.

**Steps**

1. Press Tab, enter A and commit. With A selected press Enter, name the sibling B and commit.
2. Select B, press Shift+Tab and name the new parent P.
3. Reopen after saving.

**Expected result**

R has children A and P. P has child B. The four labels and the parent relationships persist.

### VE-079 Act on a branch without moving a neighbor

- **Priority** P1
- **Area** Mind maps
- **Environment** Desktop

**Setup and test data**

Root R has child A with children X and Y, plus sibling B. A sticky note lies outside the map.

**Steps**

1. Drag A, reorder it after B with Branch, then move it under B.
2. Change the map layout and collapse A. Inspect the descendant count, then expand.

**Expected result**

X and Y follow A. Collapse hides exactly two descendants and expansion restores them. The sticky note keeps its position.

### VE-080 Reject cyclic parent relationships

- **Priority** P0
- **Area** Mind maps
- **Environment** Desktop

**Setup and test data**

In a copy of a valid map set the root’s parentId to a descendant’s ID. Keep a separate valid flowchart loop A to B to A.

**Steps**

1. Open the cyclic mind map, then open the flowchart and choose Fit.

**Expected result**

The invalid tree is rejected without a hang. The valid flowchart loop opens with both directions visible.

### VE-081 Preview without inserting

- **Priority** P1
- **Area** Templates
- **Environment** Desktop

**Setup and test data**

Existing Board contains a single note KEEP.

**Steps**

1. Open Templates, preview Brainstorming and close the gallery without inserting.
2. Press Fit and inspect Objects.

**Expected result**

KEEP is the only object. Previewing changes neither the canvas nor its undo history.

### VE-082 Insert a template as one edit

- **Priority** P0
- **Area** Templates
- **Environment** Desktop

**Setup and test data**

A Board with one note. Use separate runs for Brainstorming, Project planning, Event planning, Objectives and key results, Step-by-step process and Approval with rework.

**Steps**

1. Preview and insert the named template. Undo once, then redo.
2. Insert it again and rename a node in the second copy. Save and reopen.

**Expected result**

One undo removes the complete first insertion only. Both copies reopen independently with valid branches or links. The original note stays intact.

### VE-083 Duplicate an entire Board block

- **Priority** P0
- **Area** Board
- **Environment** Desktop

**Setup and test data**

Visual document with an inline Board containing connected nodes Alpha and Beta.

**Steps**

1. Use its block handle and Duplicate. In the copy rename Alpha to Copy and move Beta.
2. Save and reopen both Boards. Undo one more move in the copy.

**Expected result**

The original retains its labels, positions and connection. The copy has its own preview and history. Both Boards validate on reload.

### VE-084 Reject duplicate Board IDs

- **Priority** P0
- **Area** Board validation
- **Environment** Desktop

**Setup and test data**

In a saved test file containing two Boards, edit a copy so both board nodes have the same attrs.id.

**Steps**

1. Open the modified copy while a valid document is active.
2. Open the original and edit its second Board.

**Expected result**

The invalid copy is rejected before adoption. The original still opens and only its second Board changes.

### VE-085 Reject an orphaned connector

- **Priority** P0
- **Area** Board validation
- **Environment** Desktop

**Setup and test data**

In a test copy replace a connector’s to value with the string missing-id. Leave all other fields unchanged.

**Steps**

1. Open that copy, then the valid source and select the link.

**Expected result**

The bad graph never reaches the canvas. A readable error appears and the source link is still selectable.

### VE-086 Check the object count boundary

- **Priority** P1
- **Area** Board limits
- **Environment** Isolated

**Setup and test data**

In a Board fixture replicate a note into a 50 by 40 grid with unique IDs, 200 units apart. Make a second copy with one extra unique note.

**Steps**

1. Open the 2,000-object file, use Fit and edit a corner label. Save and reopen.
2. Open the 2,001-object copy.

**Expected result**

The first Board keeps all 2,000 objects and the changed label. The second is rejected as a whole. No silent trimming or freeze occurs.

### VE-087 Limit manual bends

- **Priority** P1
- **Area** Board limits
- **Environment** Desktop

**Setup and test data**

Board with one elbow connector between processes A and B.

**Steps**

1. Use Route \> Add bend until there are 16. Attempt one more and reopen after saving.
2. Use Reset to automatic.

**Expected result**

The seventeenth bend is unavailable. Sixteen bends survive the round trip. Reset removes the bends and preserves the link.

### VE-088 Validate label length in stored data

- **Priority** P1
- **Area** Board limits
- **Environment** Desktop

**Setup and test data**

Copy one valid Board file into two fixtures. Set a node’s text to exactly 280 ASCII letters in one and 281 in the other.

**Steps**

1. Open the first, edit its last letter and save. Reopen it.
2. Attempt to open the second fixture.

**Expected result**

All 280 characters persist in the first file. The longer fixture is refused before replacing the first one.

### VE-089 Capture the full Board at both densities

- **Priority** P0
- **Area** PNG export
- **Environment** Desktop

**Setup and test data**

Small Board with two labeled shapes and a connector. Zoom so one shape is offscreen. Keep the base frame below 1,000 px on each side.

**Steps**

1. Export PNG at Standard and High resolution. Record both offered sizes.
2. Inspect both outputs at full resolution in an image viewer.

**Expected result**

Both files match the offered sizes and show both labels and the entire connector without selection handles. High resolution is four times the base density within rounding.

### VE-090 Cap oversized output

- **Priority** P1
- **Area** PNG export
- **Environment** Desktop

**Setup and test data**

Place two notes roughly 12,000 units apart horizontally and 9,000 vertically. Both have distinct labels.

**Steps**

1. Choose Export PNG, note the offered dimensions and export the largest choice.
2. Inspect the bitmap dimensions and both extremes.

**Expected result**

No edge exceeds 8,192 pixels and the product is at most 32,000,000 pixels. Duplicate size choices are absent. Neither note is clipped.

### VE-091 Cancel and retry a failed export

- **Priority** P1
- **Area** PNG export
- **Environment** Isolated

**Setup and test data**

Start with an empty Board, a read-only test folder and a writable one.

**Steps**

1. Inspect Export PNG, add a note and cancel the export picker.
2. Retry to the read-only location, then export to the writable folder.

**Expected result**

Export starts disabled. Cancellation is silent. The failed write leaves the Board editable and retry produces a valid PNG with the note.

### VE-092 Include folded and offscreen content

- **Priority** P0
- **Area** Print
- **Environment** Desktop

**Setup and test data**

Multi-page document with a folded H2 containing HIDDEN, collapsed code named Demo, an image, a table and two Boards with arrows.

**Steps**

1. Choose Print / PDF and save using the PDF printer.
2. Search for HIDDEN and Demo. Inspect each page and zoom to 400% on both Boards.

**Expected result**

Folded content, full code, image and table are present. Both Boards keep sharp vector lines and arrowheads. No toolbar, caret, collapse controls or clipped rows appear.

### VE-093 Clean up after cancelling print

- **Priority** P1
- **Area** Print
- **Environment** Desktop

**Setup and test data**

Visual document with an unsaved paragraph FIRST.

**Steps**

1. Open Print / PDF and cancel three times.
2. Add SECOND and print to PDF once. Return to the document and undo the edit.

**Expected result**

The PDF has one copy each of FIRST and SECOND. The editor retains its original title and undo history. Printing never marks unsaved work saved.

### VE-094 Repeat canvas entry and exit

- **Priority** P1
- **Area** Stability
- **Environment** Desktop

**Setup and test data**

One saved Board with notes A and B. Record the initial position of A.

**Steps**

1. Open the Board, move A one arrow step right, return to the document and repeat 100 times. Save every ten cycles.
2. Reopen the file, compare A and B with their initial positions and move A once more.

**Expected result**

Each cycle moves A one step. B never moves. All ten saves complete. The last keypress still moves A just once and no stale canvas covers the document.

### VE-095 Cancel interrupted pointer gestures

- **Priority** P1
- **Area** Board
- **Environment** Desktop

**Setup and test data**

A Board has two connected shapes. Record their positions and sizes.

**Steps**

1. Start dragging one shape and press Escape before release.
2. Start resizing the other, press Escape, release and move the pointer away.
3. Make a normal drag, then undo it.

**Expected result**

Cancelled gestures leave both shapes and endpoints at their original geometry. No object follows the released pointer. Undo reverses the subsequent drag.

### VE-096 Restore a rich document under edit

- **Priority** P0
- **Area** Recovery
- **Environment** Isolated

**Setup and test data**

In an isolated profile create a Visual table containing ROW, an embedded PNG and a Board. Rename a note SNAP and commit the label.

**Steps**

1. Stay in the canvas until visual-editor-draft.json contains SNAP, then end the test process.
2. Relaunch, restore and inspect all three blocks. Edit the restored note and save.

**Expected result**

The table, image and Board are complete. The restored note is editable and its new label appears in the saved preview.

## Markdown Editor

### MD-001 Create and reopen offline

- **Priority** P0
- **Area** First use
- **Environment** Isolated

**Setup and test data**

Fresh Windows test profile, packaged WITS Tools, network disconnected, empty writable folder.

**Steps**

1. Launch as a standard user and choose Editor \> New file \> Markdown Editor.
2. Type FIRST, start a blank line and use / to insert a Task list with Done checked and Next unchecked, then save as First.md.
3. Quit fully, relaunch and open First.md from Recent.

**Expected result**

The editor works without setup or sign-in. FIRST and both checkbox states return. No draft prompt appears after the successful save.

### MD-002 First save without a suffix

- **Priority** P0
- **Area** First use
- **Environment** Desktop

**Setup and test data**

New Markdown document containing Café 東京. Empty test folder.

**Steps**

1. Press Ctrl+S and enter Notes without an extension.
2. Append END, press Ctrl+S again and reopen the file.

**Expected result**

Only Notes.md exists. Its name matches the toolbar. Both markers appear once and the second save uses the same path.

### MD-003 Save an empty document

- **Priority** P1
- **Area** File actions
- **Environment** Desktop

**Setup and test data**

Fresh blank Markdown session and empty folder.

**Steps**

1. Choose Save and name it Blank.md.
2. Open Blank.md, type Start, save and reopen.

**Expected result**

The empty file opens as an editable blank document. The second open shows only Start.

### MD-004 Fork a working copy

- **Priority** P0
- **Area** File actions
- **Environment** Desktop

**Setup and test data**

A.md contains BASE. Folder B is empty.

**Steps**

1. Append COPY and use Ctrl+Shift+S to save B/Copy.md.
2. Append LATER and press Ctrl+S.
3. Open both paths separately.

**Expected result**

A.md still contains only BASE. Copy.md contains BASE, COPY and LATER in order. Each shortcut opens its own file.

### MD-005 Cancel the first save

- **Priority** P0
- **Area** File actions
- **Environment** Isolated

**Setup and test data**

Unsaved Markdown document containing HOLD. Use an isolated profile.

**Steps**

1. Press Ctrl+S and cancel the picker.
2. Check the toolbar and Recent, then retry Save as Held.md and reopen.

**Expected result**

Cancellation produces no failure or success alert, new file or shortcut. HOLD remains unsaved until retry and appears in Held.md.

### MD-006 Cancel a replacement

- **Priority** P0
- **Area** File actions
- **Environment** Desktop

**Setup and test data**

A.md is saved with BASE. Append a new paragraph KEEP.

**Steps**

1. Press Ctrl+N and choose Cancel.
2. Repeat using Escape, then save and reopen A.md.

**Expected result**

Both dismissals return to A.md without clearing KEEP. The final file contains BASE and KEEP once each.

### MD-007 Cancel Save inside New

- **Priority** P0
- **Area** File actions
- **Environment** Desktop

**Setup and test data**

Untitled Markdown document containing HOLD.

**Steps**

1. Choose New, choose Save and cancel the destination picker.
2. Return to the editor and append MORE.
3. Save as Keep.md and reopen.

**Expected result**

New stops when the picker closes. Keep.md contains both HOLD and MORE. No blank document replaces the draft.

### MD-008 Save before opening another file

- **Priority** P0
- **Area** File actions
- **Environment** Desktop

**Setup and test data**

Saved A.md and B.md contain A1 and B1. Append A2 to A.md.

**Steps**

1. Press Ctrl+O, choose Save for A.md and open B.md.
2. Press Undo in B.md and inspect both files.

**Expected result**

B.md opens with B1 only and cannot undo edits from A.md. A.md contains A1 and A2.

### MD-009 Discard before starting fresh

- **Priority** P0
- **Area** File actions
- **Environment** Isolated

**Setup and test data**

In a disposable profile open A.md containing BASE. Add DROP and wait for a draft write.

**Steps**

1. Choose New and Discard.
2. Try Undo in the blank file. Quit and relaunch, then open A.md.

**Expected result**

The blank document cannot recover DROP. A.md contains only BASE and the discarded draft does not reappear.

### MD-010 Cancel Open and Save As

- **Priority** P1
- **Area** File actions
- **Environment** Desktop

**Setup and test data**

A.md is saved and unchanged.

**Steps**

1. Cancel Open, then cancel Save As.
2. Type STILL HERE, save and inspect A.md and Recent.

**Expected result**

Both cancellations are silent. A.md remains the active path with one shortcut and receives STILL HERE.

### MD-011 Detect an equal-length edit

- **Priority** P0
- **Area** Conflict
- **Environment** Desktop

**Setup and test data**

Open test file A.md containing AAA. Make a local edit LOCAL.

**Steps**

1. In another editor replace AAA on disk with BBB while keeping the format valid and byte count equal.
2. Press Save, then try Save As to A.md itself.
3. Save As to Fork.md and reopen both files.

**Expected result**

Both same-path writes stop with a conflict and offer Save As. A.md keeps BBB. Fork.md has AAA and LOCAL. The conflict clears on success.

### MD-012 Move the original during editing

- **Priority** P0
- **Area** Conflict
- **Environment** Isolated

**Setup and test data**

Open a disposable A.md and append LOCAL.

**Steps**

1. Rename the original to Moved.md in Explorer.
2. Press Ctrl+S, then Save As to New.md.
3. Compare both files.

**Expected result**

The missing original triggers a warning. No silent recreation occurs. Moved.md is unchanged and New.md contains LOCAL.

### MD-013 Change only the timestamp

- **Priority** P1
- **Area** Conflict
- **Environment** Desktop

**Setup and test data**

A.md is open with an unsaved marker NEW. Record the file hash.

**Steps**

1. Update only the test file’s modified time and verify the hash is identical.
2. Save normally and reopen.

**Expected result**

Identical original bytes allow Save. NEW is present once with no false conflict.

### MD-014 Destination denies writes

- **Priority** P0
- **Area** Write failure
- **Environment** Isolated

**Setup and test data**

Open A.md in a disposable folder and append LOCAL. Keep a second folder writable.

**Steps**

1. Remove create permission in the test folder after opening A.md.
2. Choose Save. Check the original bytes and status.
3. Save As to the writable folder and restore permissions.

**Expected result**

One actionable error appears without raw system diagnostics. The original is intact, LOCAL remains editable and the retry saves it.

### MD-015 Insufficient space during replacement

- **Priority** P0
- **Area** Write failure
- **Environment** Isolated

**Setup and test data**

Use a disposable quota-limited volume with A.md and a separate writable recovery location. Record A.md hash.

**Steps**

1. Append 256 KiB of text and leave less than 16 KiB free on the test volume.
2. Save, compare A.md to its original hash, then increase the quota and retry.
3. Reopen A.md.

**Expected result**

The failed write preserves the hash and unsaved buffer. No success appears early. The retry stores the full addition.

### MD-016 Save fails during replacement

- **Priority** P0
- **Area** Write failure
- **Environment** Isolated

**Setup and test data**

A.md and B.md are test files. Open A.md, append KEEP and deny writes to its folder.

**Steps**

1. Request Open for B.md and choose Save for A.md when prompted.
2. Dismiss the error and save A.md under a new writable path.

**Expected result**

The failed save halts replacement. KEEP survives in the new copy. A.md and B.md stay unchanged.

### MD-017 Recover a new draft after a crash

- **Priority** P0
- **Area** Recovery
- **Environment** Isolated

**Setup and test data**

Disposable Windows profile. Monitor %LOCALAPPDATA%\\com.user.wits-tools\\markdown-draft.json for completed writes.

**Steps**

1. Create an untitled document and enter SNAP-1, then SNAP-2 on a new line.
2. Wait for both markers in the draft, end only the test app process, relaunch and enter Markdown Editor.
3. Restore, save, quit and reopen.

**Expected result**

Both lines return in order as unsaved work. First save asks for a path. The saved copy opens without another prompt.

### MD-018 Keep the last complete snapshot

- **Priority** P0
- **Area** Recovery
- **Environment** Instrumented

**Setup and test data**

Isolated process with a draft containing ONE. A test double holds the next draft write before it reaches disk.

**Steps**

1. Append TWO and wait for the held write.
2. Terminate the test process, relaunch and Restore.
3. Edit and save the recovered document.

**Expected result**

The last committed snapshot contains ONE. No partial TWO or damaged content appears. Recovery allows normal saving.

### MD-019 Recover against a changed original

- **Priority** P0
- **Area** Recovery
- **Environment** Isolated

**Setup and test data**

A.md has BASE. Append LOCAL and confirm the draft contains LOCAL in a test profile.

**Steps**

1. End the test process and change the saved text to OTHER externally.
2. Relaunch, Restore and choose Save.
3. Save As to Rescued.md.

**Expected result**

Recovery retains the original file identity. Save detects the change. A.md keeps OTHER and Rescued.md keeps BASE with LOCAL.

### MD-020 Decline an old draft

- **Priority** P0
- **Area** Recovery
- **Environment** Isolated

**Setup and test data**

Use a disposable profile with a saved A.md and a crash draft containing DROP.

**Steps**

1. Enter Markdown Editor and choose the draft discard option.
2. Quit, relaunch and open A.md.

**Expected result**

No later prompt offers DROP. The saved version of A.md remains unchanged and editable.

### MD-021 Order delayed writes and clearing

- **Priority** P0
- **Area** Recovery
- **Environment** Instrumented

**Setup and test data**

In a test build, hold the first markdown-draft.json write before completion. Use saved A.md.

**Steps**

1. Append ONE, wait 700 ms, append TWO and wait 700 ms.
2. Request Save, release the held write and wait for all writes.
3. Quit, relaunch and open A.md.

**Expected result**

A.md contains ONE and TWO in order. No delayed write brings back a stale prompt or overwrites the new revision.

### MD-022 Suppress repeat outage notices

- **Priority** P1
- **Area** Recovery
- **Environment** Instrumented

**Setup and test data**

In a test build simulate failed writes to markdown-draft.json while document saves remain available.

**Steps**

1. Make three edits one second apart. Count alerts.
2. Allow writes, edit and wait for success. Fail the next write and edit again.
3. Restore writes and save.

**Expected result**

The first outage produces one warning and a persistent status. Success clears the status. The second outage produces exactly one new warning.

### MD-023 Handle a damaged draft

- **Priority** P0
- **Area** Recovery
- **Environment** Isolated

**Setup and test data**

With the test app closed, put an incomplete JSON object in %LOCALAPPDATA%\\com.user.wits-tools\\markdown-draft.json in an isolated profile. Keep a valid A.md.

**Steps**

1. Launch Markdown Editor and inspect the recovery notice.
2. Open A.md and save a copy under a new name.

**Expected result**

A readable warning replaces a crash or endless prompt. No damaged content enters A.md. Opening and saving valid work still succeeds.

### MD-024 Repeat commands during Save

- **Priority** P0
- **Area** Concurrency
- **Environment** Instrumented

**Setup and test data**

Test build with native Save delayed by three seconds. A.md contains an unsaved marker RACE.

**Steps**

1. Press Ctrl+S ten times during the delay, then Ctrl+N and Ctrl+O.
2. Release Save, append AFTER, save again and reopen.

**Expected result**

Only one initial write completes. No queued picker or reset replaces A.md. RACE and AFTER each appear once.

### MD-025 Quit while a write is pending

- **Priority** P0
- **Area** Concurrency
- **Environment** Instrumented

**Setup and test data**

Use an isolated test instance with Save paused before file replacement. Append END to A.md.

**Steps**

1. Start Save, request Quit twice and inspect the file before releasing Save.
2. Resume the write, wait for completion, quit and reopen.

**Expected result**

The app remains open while busy. A.md stays complete before replacement and contains END afterward. No duplicate close prompt or stale draft remains.

### MD-026 Resume and undo a suspended edit

- **Priority** P1
- **Area** Navigation
- **Environment** Desktop

**Setup and test data**

A.md contains BASE. Create a separate paragraph EXTRA and wait one second.

**Steps**

1. Go to the dashboard, return to Editor and choose Resume Markdown.
2. Undo the last edit, redo it, then save and reopen.

**Expected result**

The live document resumes with EXTRA. Undo removes the edit and redo restores it exactly once. The file retains the result.

### MD-027 Complete a save without a mouse

- **Priority** P1
- **Area** Keyboard
- **Environment** Desktop

**Setup and test data**

Start on Editor home in the packaged app with keyboard focus visible.

**Steps**

1. Use Tab and Enter to create a new Markdown document.
2. Type KEY, press Ctrl+S and save from the keyboard.
3. Press Ctrl+N, then Ctrl+O and reopen the saved file.

**Expected result**

Focus reaches each required action, native dialogs return control and KEY is present. No unrelated editor responds.

### MD-028 Use menus in a small window

- **Priority** P1
- **Area** Layout
- **Environment** Desktop

**Setup and test data**

Markdown document in Formatted with text at the bottom of an 800 × 600 window at 150Formatted Windows scaling.

**Steps**

1. Open the slash menu near the lower edge and navigate results with arrows.
2. Resize the window, close the menu and open Save As.
3. Cancel and type END.

**Expected result**

The highlighted choice stays reachable. Cancel returns to an editable page with no stranded overlay. END appears at the intended position.

### MD-029 Commit and cancel IME text

- **Priority** P1
- **Area** Input
- **Environment** Desktop

**Setup and test data**

Enable a Japanese IME in Formatted. Start with Left and Right on separate lines.

**Steps**

1. Compose 東京 after Left and confirm the candidate with Enter.
2. Start another composition and cancel it with Escape.
3. Add café and 👩🏽‍💻, save and reopen.

**Expected result**

東京 occurs once with no extra block. The cancelled candidate is absent. Accents, emoji and Right remain intact.

### MD-030 Limit formatting to the selection

- **Priority** P1
- **Area** Editing
- **Environment** Desktop

**Setup and test data**

In Formatted type alpha beta gamma.

**Steps**

1. Make beta bold and italic. Remove italic, then apply Inline code to gamma.
2. Save and reopen. Select each word and check its formatting.

**Expected result**

The word alpha is plain, beta is bold only and gamma is inline code. Spaces and text order are unchanged.

### MD-031 Reject an unsupported link and recover

- **Priority** P1
- **Area** Editing
- **Environment** Desktop

**Setup and test data**

In Formatted select the word Docs between two plain words.

**Steps**

1. Choose Link, enter ftp://example.org and apply.
2. Correct it to https://example.org, apply and reopen the file after saving.
3. Clear the URL and apply again.

**Expected result**

The first URL produces guidance with the text intact. Only Docs links to the corrected URL. Clearing it removes the link and retains Docs.

### MD-032 Move a complete heading section

- **Priority** P1
- **Area** Editing
- **Environment** Desktop

**Setup and test data**

In Formatted create H2 Build with body A, H3 Compile and a list, then H2 Ship with body B.

**Steps**

1. Use Block actions to move Build below Ship.
2. Undo and redo the move, then save and reopen.

**Expected result**

Ship and B come first. Build, A, Compile and the list move as one section. Undo restores the original order.

### MD-033 Reject a drop inside a section

- **Priority** P1
- **Area** Editing
- **Environment** Desktop

**Setup and test data**

In Formatted create H2 Parent, H3 Child, body KEEP and a peer H2 End.

**Steps**

1. Drag Parent by its handle and try dropping it inside Child.
2. Release, append OK to End, save and reopen.

**Expected result**

The invalid move leaves the tree intact. No duplicate or missing heading appears. End accepts OK.

### MD-034 Change syntax highlighting without changing code

- **Priority** P1
- **Area** Code
- **Environment** Desktop

**Setup and test data**

In Formatted insert a Code block. Enter PORT=3000 and NAME="A#B" on separate lines.

**Steps**

1. Name the block Config. Switch rapidly from JavaScript to YAML to dotenv, then Plain text.
2. Collapse and expand, choose Copy and paste into a plain text editor.
3. Save and reopen.

**Expected result**

The final language shows plain text without stale colors. The copied text contains the two original lines only. Config and the code survive reopening.

### MD-035 Accept the image size boundary

- **Priority** P1
- **Area** Images
- **Environment** Desktop

**Setup and test data**

Use a valid, decodable PNG of exactly 16,777,216 bytes in a fresh document in Formatted.

**Steps**

1. Insert the PNG using Insert image.
2. Save, fully quit, reopen and inspect the image.

**Expected result**

One intact image appears before and after reopening. The limit allows exactly 16 MiB.

### MD-036 Reject an oversized selection atomically

- **Priority** P0
- **Area** Images
- **Environment** Desktop

**Setup and test data**

In Formatted put the caret on a blank line between paragraphs LEFT and RIGHT. Prepare a small PNG and a valid PNG of 16,777,217 bytes.

**Steps**

1. Select both in one Insert image operation.
2. Check the text and retry with the small PNG alone.
3. Save and reopen.

**Expected result**

One size error appears on the first attempt. Neither image enters the document until retry. The saved file contains just the small image between the markers.

### MD-037 Sustain one hour of editing

- **Priority** P1
- **Area** Stability
- **Environment** Isolated

**Setup and test data**

Disposable A.md in Formatted. Record app and WebView memory after warm-up. Use a one-minute timer.

**Steps**

1. For 60 rounds append a paragraph numbered 01 through 60, bold its number, undo and redo the formatting.
2. Every fifth round save, visit the dashboard and resume. Log memory every ten rounds.
3. Quit, reopen and count the paragraphs.

**Expected result**

All 60 numbers occur once in order and remain bold. All 12 saves complete. No crash or duplicated command occurs. Each interaction responds within 10 seconds. Flag three consecutive increases above 20% in idle memory for investigation.

### MD-038 Keep work after a cancelled save and crash

- **Priority** P0
- **Area** Recovery
- **Environment** Isolated

**Setup and test data**

Disposable profile, new Markdown document containing ONLY-COPY. No previous draft exists.

**Steps**

1. Press Ctrl+S immediately. Cancel the picker, end only the test process and reopen Markdown Editor.
2. Choose Restore and save to Recovered.md.

**Expected result**

The pre-save snapshot restores ONLY-COPY even though the picker was cancelled. The saved result reopens normally.

### MD-039 Interrupt an existing file replacement

- **Priority** P0
- **Area** Atomic save
- **Environment** Instrumented

**Setup and test data**

Use a disposable debug build. Open A.md with OLD, record the hash and change OLD to NEW. Break after syncing the staged file and before its final rename.

**Steps**

1. Save and end the test process at the breakpoint.
2. Check A.md before relaunch. Restore the draft and save again.

**Expected result**

The on-disk hash still matches OLD. The complete NEW revision is recoverable. Retrying saves NEW without an empty or partially written file.

### MD-040 Decline an overwrite

- **Priority** P0
- **Area** File actions
- **Environment** Desktop

**Setup and test data**

A.md contains A, B.md contains B. Append NEW to A.md.

**Steps**

1. Choose Save As and select existing B.md. Decline replacement and dismiss the picker.
2. Press Ctrl+S and reopen both files.

**Expected result**

B.md keeps B. A.md receives NEW. No false success appears when replacement is declined.

### MD-041 Indent a single paragraph

- **Priority** P1
- **Area** Editing
- **Environment** Desktop

**Setup and test data**

In Formatted create three top-level paragraphs One, Two and Three.

**Steps**

1. Place the caret in Two. Press Tab twice, then Shift+Tab once.
2. Save and reopen. Inspect the leading characters, then outdent again.

**Expected result**

Only Two has one pair of U+00A0 spaces. The last outdent removes the pair without merging paragraphs or entering code.

### MD-042 Duplicate and remove a block

- **Priority** P1
- **Area** Editing
- **Environment** Desktop

**Setup and test data**

In Formatted type paragraphs A, B and C.

**Steps**

1. Use Block actions to duplicate B. Rename the copy B2.
2. Delete the original B, undo once and save. Reopen.

**Expected result**

The result reads A, B, B2, C in order. Editing the copy did not change B. Undo restores only the deleted block.

### MD-043 Paste plain text and undo as one action

- **Priority** P1
- **Area** Input
- **Environment** Desktop

**Setup and test data**

In Formatted select REPLACE between LEFT and RIGHT. The clipboard has plain text only, with 100 numbered lines from 001 to 100.

**Steps**

1. Paste, undo once, redo and save. Reopen the document.
2. Inspect both boundary words and count the numbered lines.

**Expected result**

Undo restores REPLACE. After redo and reopen, all 100 lines occur once in order between LEFT and RIGHT. No image error appears.

### MD-044 Share an unsaved revision offline

- **Priority** P0
- **Area** Portability
- **Environment** Desktop

**Setup and test data**

Open Implementation Plan.md containing BASE with a local screenshots/login.png beside it. Use an empty export folder and a second Windows profile.

**Steps**

1. In Source add !\[Login\](./screenshots/login.png). Switch to Formatted, paste a different screenshot and add DRAFT.
2. Export package. Move the entire Implementation\_Plan folder to the second profile and open its Markdown offline.
3. Inspect the original and active editor.

**Expected result**

The package contains Implementation Plan.md, DRAFT and two working images under img. The original still contains only BASE. The active buffer remains unsaved.

### MD-045 Retain a long Markdown extension

- **Priority** P1
- **Area** File types
- **Environment** Desktop

**Setup and test data**

Create Notes.MARKDOWN in UTF-8 with # Title and a blank line followed by Body.

**Steps**

1. Open via Editor \> Open file, edit the heading in Formatted and press Ctrl+S.
2. Reopen from Recent and inspect the folder.

**Expected result**

The heading edit persists in Notes.MARKDOWN. No appended .md or duplicate shortcut appears.

### MD-046 Reject invalid UTF-8 safely

- **Priority** P0
- **Area** Encoding
- **Environment** Isolated

**Setup and test data**

Bad.md contains bytes FF FE 41 00. Keep a valid unsaved Source buffer with KEEP in a disposable profile.

**Steps**

1. Choose Open, choose Discard at the replacement prompt and pick Bad.md.
2. Inspect the active text, then save as Good.md.

**Expected result**

A UTF-8 message appears. The failed replacement preserves KEEP and the previous file association until Save As. Good.md contains KEEP.

### MD-047 Preserve BOM and CRLF after both edit modes

- **Priority** P0
- **Area** Encoding
- **Environment** Desktop

**Setup and test data**

A UTF-8 file begins with bytes EF BB BF and contains # Title, a blank line and Body separated by CRLF.

**Steps**

1. Change Title to New in Formatted and save.
2. In Source append another paragraph and save. Inspect the bytes after each save.

**Expected result**

Each file starts with exactly one BOM. Every newline uses CRLF. The visible heading has no extra character and both edits survive.

### MD-048 Preserve LF without introducing a BOM

- **Priority** P1
- **Area** Encoding
- **Environment** Desktop

**Setup and test data**

Use UTF-8 without BOM and LF endings. Include variations of café in composed and decomposed form and 漢字.

**Steps**

1. Edit only the final word in Source. Save and compare bytes outside that word.
2. Reopen and copy both accent variants.

**Expected result**

The original accent sequences and LF bytes are unchanged, no BOM is added and the copied text matches the source.

### MD-049 Open and edit exactly 8 MiB

- **Priority** P0
- **Area** File limits
- **Environment** Desktop

**Setup and test data**

Prepare 8,388,608 UTF-8 bytes beginning with a raw HTML comment to keep Source active. Fill with 128-byte lines ending in LF.

**Steps**

1. Open, replace one ASCII character on the last line with Z and save.
2. Check size and compare the first and last lines after reopening.

**Expected result**

The 8 MiB file opens in Source. The saved byte count is unchanged, the first line matches and Z appears at the intended offset.

### MD-050 Reject a file one byte over 8 MiB

- **Priority** P0
- **Area** File limits
- **Environment** Desktop

**Setup and test data**

A clean A.md is active. Large.md contains 8,388,609 ASCII bytes.

**Steps**

1. Try to open Large.md, then append OK to the displayed buffer and save.
2. Compare both files.

**Expected result**

An 8 MiB error appears. A.md receives OK. Large.md remains byte-identical and never appears as a successful open.

### MD-051 Cross the save limit with Unicode

- **Priority** P0
- **Area** File limits
- **Environment** Desktop

**Setup and test data**

Open a Source-only file of 8,388,606 bytes with a leading HTML comment. Record its hash.

**Steps**

1. Append the three-byte UTF-8 character 界 and press Save.
2. Compare the original hash. Replace 界 with AB and save again.
3. Reopen and check the final two bytes.

**Expected result**

The first save fails at 8,388,609 bytes without truncation. The edit stays visible. The retry at 8,388,608 bytes persists AB.

### MD-052 Cancel Open after choosing Discard

- **Priority** P0
- **Area** Replacement
- **Environment** Isolated

**Setup and test data**

Unsaved Source buffer containing HOLD. Use a test profile with a completed recovery snapshot.

**Steps**

1. Choose Open, choose Discard, then cancel the file picker.
2. Wait for recovery, end the test process and restore on relaunch.

**Expected result**

The cancelled picker leaves HOLD visible and unsaved. Recovery still offers HOLD because no replacement succeeded.

### MD-053 Wrap selected text without its spaces

- **Priority** P1
- **Area** Source
- **Environment** Desktop

**Setup and test data**

In Source enter A two B with one space on each side of two.

**Steps**

1. Select both surrounding spaces with two. Choose Bold \> Asterisks and inspect.
2. Undo and repeat with Underscores. Undo and repeat with Italic.

**Expected result**

The results are A \*\*two\*\* B, A \_\_two\_\_ B and A \*two\* B. Neither outer space moves inside the markup.

### MD-054 Insert formatting at the caret

- **Priority** P1
- **Area** Source
- **Environment** Desktop

**Setup and test data**

In Source type Left followed by a space and Right. Place the caret before Right.

**Steps**

1. Choose Bold \> Asterisks and type NEW.
2. Undo the typing and the insertion, then redo both.

**Expected result**

The result is Left \*\*NEW\*\*Right. The caret starts between the markers. Undo restores Left Right and redo restores the formatted text.

### MD-055 Complete a new fenced block

- **Priority** P1
- **Area** Source
- **Environment** Desktop

**Setup and test data**

Empty Source pane.

**Steps**

1. Type \`\`\`.env and press Enter. Type KEY=1.
2. Inspect the closing line, move to the following blank line and type AFTER.
3. Save and reopen in Formatted.

**Expected result**

Exactly one matching closing fence is inserted. KEY=1 is inside the .env block and AFTER is a separate paragraph.

### MD-056 Avoid duplicating paired fences

- **Priority** P1
- **Area** Source
- **Environment** Desktop

**Setup and test data**

Paste a complete four-tilde YAML fence containing key: value and a matching closer into Source.

**Steps**

1. Press Enter at the end of the opener. Then press Enter at the end of the closer.
2. Count fence lines and inspect the body.

**Expected result**

Only the original two four-tilde fences remain. The first Enter creates a blank code line. The second adds space outside the block.

### MD-057 Switch repeatedly without edits

- **Priority** P0
- **Area** Conversion
- **Environment** Desktop

**Setup and test data**

UTF-8 .md with \_\_bold\_\_, \_italic\_, an ordered list starting at 2 and a final LF. Record the file hash.

**Steps**

1. Open in Formatted. Alternate Source and Formatted 50 times without editing.
2. Save As to a fresh path and compare bytes.

**Expected result**

Both files match the initial hash. No normalization, accumulating whitespace, extra markers or unsaved status appears from switching alone.

### MD-058 Commit the last Formatted keystroke

- **Priority** P0
- **Area** Conversion
- **Environment** Desktop

**Setup and test data**

In a supported Markdown file create the paragraph START in Formatted.

**Steps**

1. Type END and immediately press Ctrl+S before the 500 ms draft delay expires.
2. Switch to Source and then reopen the saved file.

**Expected result**

STARTEND appears exactly once on disk and in both modes. There is no later stale draft.

### MD-059 Keep YAML front matter in Source

- **Priority** P0
- **Area** Conversion
- **Environment** Desktop

**Setup and test data**

Create a file with lines ---, title: Note, ---, # Body in that order.

**Steps**

1. Open it and observe the selected mode. Click Formatted twice.
2. Change only Body in Source and save.
3. Remove the metadata from a copy and retry Formatted.

**Expected result**

Source is selected automatically. Explicit attempts explain front matter without stacking notices. The saved metadata is unchanged and the clean copy converts.

### MD-060 Recognize TOML front matter

- **Priority** P1
- **Area** Conversion
- **Environment** Desktop

**Setup and test data**

File begins with +++, title = "Test", +++ and # Heading on successive lines.

**Steps**

1. Open the file and request Formatted.
2. Edit Heading in Source, save and inspect the first three lines.

**Expected result**

The editor identifies front matter. The three metadata lines stay unchanged and the heading edit persists.

### MD-061 Keep raw HTML literal

- **Priority** P0
- **Area** Conversion
- **Environment** Desktop

**Setup and test data**

In Source paste \<!-- Keep this --\> followed by a blank line and # Note.

**Steps**

1. Request Formatted and inspect the reason.
2. Save and reopen. Delete just the comment and try Formatted again.

**Expected result**

Raw HTML stays editable in Source. No comment disappears on save. Once removed, conversion displays Note as a heading and the old notice clears.

### MD-062 Protect pipe tables

- **Priority** P0
- **Area** Conversion
- **Environment** Desktop

**Setup and test data**

Create a Markdown file with lines | A | B |, | --- | --- | and | x | y |.

**Steps**

1. Open and request Formatted. Change y to z in Source.
2. Save and inspect all three lines externally.

**Expected result**

The editor identifies tables as Source-only. Both header and separator remain identical. The only data change is y to z.

### MD-063 Separate dividers from headings

- **Priority** P1
- **Area** Conversion
- **Environment** Desktop

**Setup and test data**

Use two files. One starts with --- followed by a blank line and Body. The other has Title immediately above ---.

**Steps**

1. Open each file in Formatted and edit the text. Return to Source, save and reopen.

**Expected result**

The first renders a horizontal rule. The second renders a level-two heading. Neither triggers a front matter warning or changes meaning after saving.

### MD-064 Recover from failed serialization

- **Priority** P0
- **Area** Conversion
- **Environment** Instrumented

**Setup and test data**

In a component test make the Formatted serializer throw once. Saved A.md contains OLD. Change it to NEW in Formatted.

**Steps**

1. Request Source while the failure is armed. Inspect the visible pane and file.
2. Restore serialization, request Source again and save.

**Expected result**

An actionable conversion error leaves Formatted active with NEW. Disk still contains OLD until retry. Source and disk then both contain NEW.

### MD-065 Reject a lossy conversion

- **Priority** P0
- **Area** Conversion
- **Environment** Instrumented

**Setup and test data**

In a component test supply \[Docs\](./one.md) to checkedVisualContent and have the serializer return \[Docs\](./two.md). Keep a clean control with the original target.

**Steps**

1. Request Formatted with the mismatched serializer. Inspect Source.
2. Restore the normal serializer and retry.

**Expected result**

The changed destination blocks conversion even though the label matches. Source retains ./one.md. The clean control opens in Formatted.

### MD-066 Preserve leading rows and paragraph gaps

- **Priority** P1
- **Area** Whitespace
- **Environment** Desktop

**Setup and test data**

In Source paste seven LF characters, Text, four LF characters, End and two LF characters.

**Steps**

1. Switch to Formatted and change Text to Updated. Save and reopen in Source.
2. Count the blank lines and locate Updated.

**Expected result**

Updated starts on line 8. Four line breaks separate Updated and End. Two trailing line breaks remain.

### MD-067 Keep indentation below code

- **Priority** P1
- **Area** Whitespace
- **Environment** Desktop

**Setup and test data**

In Source enter a closed plaintext fence containing example, a blank line and Indented preceded by two U+00A0 spaces.

**Steps**

1. In Formatted append ! to Indented, save and reopen.
2. Inspect the first two characters of the paragraph.

**Expected result**

Both nonbreaking spaces survive. Indented! remains outside the code block.

### MD-068 Keep nested lists and starting numbers

- **Priority** P1
- **Area** Formatted
- **Environment** Desktop

**Setup and test data**

Source has 2. Build and 3. Ship, with a nested bullet Notify under Ship indented three spaces.

**Steps**

1. Open Formatted and change Notify to Alert. Return to Source and reopen after saving.

**Expected result**

The list still starts at 2. Ship is item 3 and Alert is its child. No extra top-level bullet appears.

### MD-069 Toggle task state and round-trip

- **Chromium automation** Partial. Covers step 1 and verifies the displayed checkboxes after switching back to Formatted mode.
- **Priority** P1
- **Area** Formatted
- **Environment** Desktop

**Setup and test data**

Source contains - \[ \] Draft and - \[x\] Done on separate lines.

**Steps**

1. In Formatted check Draft and clear Done. Return to Source.
2. Save, reopen and inspect both checkboxes.

**Expected result**

Source has - \[x\] Draft and - \[ \] Done. The same two states return after reopening.

### MD-070 Resume an interrupted slash query

- **Priority** P1
- **Area** Formatted
- **Environment** Desktop

**Setup and test data**

In a blank Formatted paragraph type /hea and highlight Heading 2. A second paragraph contains Body.

**Steps**

1. Move the caret to Body and then back to the end of /hea.
2. Press Enter and type Plan. Switch to Source.

**Expected result**

The menu closes away from the query and reopens with Heading 2 selected. Source contains ## Plan and Body with no leftover /hea.

### MD-071 Keep literal Markdown inside inline code

- **Priority** P1
- **Area** Formatted
- **Environment** Desktop

**Setup and test data**

In Source enter \*\*Bold\*\*, \*italic\* and \`\*\*literal\*\*\`.

**Steps**

1. Open Formatted and change Bold to Strong without editing the code.
2. Switch to Source and reopen after saving.

**Expected result**

Strong is bold, italic is italic and the code span still contains the literal double asterisks.

### MD-072 Preserve caption escapes and metadata

- **Priority** P1
- **Area** Code
- **Environment** Desktop

**Setup and test data**

Paste a complete fence with opening line \`\`\`yaml linenos title="Example \\"one\\"" and body name: value.

**Steps**

1. Inspect the caption in Formatted. Change value to new in the code and save.
2. Reopen in Source and inspect the fence info and body.

**Expected result**

The caption displays Example "one". The saved opening retains yaml linenos and an escaped caption. Only the body value changes.

### MD-073 Contain a nested Markdown example

- **Priority** P1
- **Area** Code
- **Environment** Desktop

**Setup and test data**

Source uses a three-tilde markdown fence around a complete triple-backtick JavaScript block containing run().

**Steps**

1. In Formatted edit run() to next() inside the outer block.
2. Save and reopen in both modes.

**Expected result**

The inner backticks remain literal code. The outer fence is long enough or uses a different marker. There is one outer block and no stray closing fence.

### MD-074 Keep intentional terminal blank lines

- **Priority** P1
- **Area** Code
- **Environment** Desktop

**Setup and test data**

Prepare five files ending with a closed .env fence followed respectively by zero, one, two, three or four LF characters. Put one blank code line before each closer.

**Steps**

1. Edit a variable in Formatted without entering the trailing paragraph.
2. Save and count line breaks after the closing marker in Source.

**Expected result**

Each file retains its original trailing count and its blank code line. An unused editor continuation adds no newline to the zero case.

### MD-075 Paste an image over selected Source text

- **Priority** P0
- **Area** Clipboard
- **Environment** Desktop

**Setup and test data**

Source contains LEFT replace RIGHT. Clipboard offers a PNG plus fallback text FALLBACK.

**Steps**

1. Select replace and press Ctrl+V. Type X immediately after the inserted reference.
2. Switch to Formatted and save.

**Expected result**

One PNG reference replaces only replace. X follows the reference, both outer words remain and FALLBACK is absent. The image renders.

### MD-076 Fail a multi-image Source paste

- **Priority** P0
- **Area** Clipboard
- **Environment** Instrumented

**Setup and test data**

Select KEEP in Source. A test clipboard provides a valid PNG followed by invalid bytes labeled image/png.

**Steps**

1. Paste and count notifications. Inspect the full buffer and selection.
2. Retry with only the valid PNG.

**Expected result**

The failed batch produces one paste error and leaves KEEP with no partial reference. The retry inserts exactly one image.

### MD-077 Fail a Formatted paste

- **Priority** P0
- **Area** Clipboard
- **Environment** Instrumented

**Setup and test data**

Formatted contains KEEP. Configure the test image staging command to reject the next clipboard PNG.

**Steps**

1. Paste the PNG, switch to Source and compare text.
2. Return to Formatted and retry with staging working.

**Expected result**

The error appears once. Source contains exactly KEEP after failure. The successful retry inserts one image and leaves KEEP intact.

### MD-078 Prevent replacement during a Source paste

- **Priority** P0
- **Area** Concurrency
- **Environment** Instrumented

**Setup and test data**

Start Source with A and B on separate lines. Delay the image staging response by three seconds in a test build.

**Steps**

1. Paste a bitmap between the lines. During staging request Formatted, Save, New and Quit.
2. Release staging, then save and reopen.

**Expected result**

Pasting image is shown while the actions are blocked. The paste finishes once in the original buffer. A, B and the image survive.

### MD-079 Copy to plain-text and bitmap consumers

- **Priority** P1
- **Area** Clipboard
- **Environment** Desktop

**Setup and test data**

Formatted shows a fully loaded PNG with alt text Shot. Clipboard bitmap access is enabled.

**Steps**

1. Select the image and use Ctrl+C. Paste into a text editor and a bitmap editor.
2. Compare both with the original.

**Expected result**

Text contains the Markdown image reference with Shot. The bitmap has the original image dimensions and content. The document is unchanged.

### MD-080 Fall back when bitmap writing fails

- **Priority** P1
- **Area** Clipboard
- **Environment** Instrumented

**Setup and test data**

A selected image has a known Markdown reference. In a test build reject navigator.clipboard.write while allowing the copy event.

**Steps**

1. Press Ctrl+C and paste into a plain-text field.
2. Restore bitmap access and repeat into an image editor.

**Expected result**

One warning explains that the Markdown reference was copied. The text is usable. The next copy produces a bitmap.

### MD-081 Move an image block with the keyboard

- **Priority** P1
- **Area** Images
- **Environment** Desktop

**Setup and test data**

Formatted contains First, a standalone screenshot and Last in separate blocks.

**Steps**

1. Select the image paragraph. Use Block actions \> Move Up. Switch to Source.
2. Return to Formatted and drag the image below Last. Save and reopen.

**Expected result**

A single unchanged image reference moves before First and then after Last. Alt text, target and both paragraphs survive.

### MD-082 Publish and deduplicate imported files

- **Priority** P0
- **Area** Attachments
- **Environment** Desktop

**Setup and test data**

In a new document insert the same PNG twice plus one JPEG, one GIF and one WebP with distinct bytes.

**Steps**

1. Save in a fresh folder. Inspect Source and wits-images, then reopen offline.

**Expected result**

Five references render. Four distinct files use 64 hexadecimal characters and the appropriate png, jpg, gif or webp suffix. Both PNG references share one target.

### MD-083 Save As with managed and manual images

- **Priority** P0
- **Area** Attachments
- **Environment** Desktop

**Setup and test data**

Open A/Notes.md with one pasted PNG and one linked ./screenshots/manual.png. Use a fresh profile with no image cache.

**Steps**

1. Save As to B/Notes.md. Inspect the two folders.
2. Copy A/screenshots into B and reopen B/Notes.md offline.

**Expected result**

Save As copies the managed file into B/wits-images. The manual reference remains unchanged and requires the folder copy. Both previews then render.

### MD-084 Detect replaced image bytes

- **Priority** P0
- **Area** Attachments
- **Environment** Desktop

**Setup and test data**

A.md references a managed PNG. Replace that PNG externally with another valid PNG under the same hash name. Append LOCAL.

**Steps**

1. Save and inspect the original Markdown. Remove the changed reference and reinsert the intended bitmap.
2. Save and reopen.

**Expected result**

The first save reports a changed image and leaves A.md intact. LOCAL survives. Reinsertion uses a matching content hash and the new preview renders.

### MD-085 Protect a conflicting destination image

- **Priority** P0
- **Area** Attachments
- **Environment** Desktop

**Setup and test data**

A.md has a managed PNG. In B/wits-images place a different valid PNG under the same managed filename. Record both hashes.

**Steps**

1. Save As to B/Copy.md. Inspect the folder and retry to an empty folder C.

**Expected result**

The collision produces a clear error. Both PNG hashes remain unchanged and no partial Copy.md appears in B. C opens with the correct bitmap.

### MD-086 Restore a staged bitmap before first save

- **Priority** P0
- **Area** Recovery
- **Environment** Isolated

**Setup and test data**

In a disposable profile paste a PNG in Formatted, add RECOVER and wait for markdown-draft.json to contain its managed path.

**Steps**

1. End only the test process. Clear the clipboard, relaunch and Restore.
2. Save as Recovered.md and inspect wits-images on disk.

**Expected result**

RECOVER and the preview return without the original clipboard. Saving publishes the cached image and the new file opens offline.

### MD-087 Recover a missing linked file

- **Priority** P1
- **Area** Previews
- **Environment** Desktop

**Setup and test data**

Save Notes.md with !\[Login\](./screenshots/login.png) while the image is absent.

**Steps**

1. Open in Formatted and inspect the placeholder. Return to Source and verify the exact path.
2. Place the PNG at that path and reopen the document.

**Expected result**

The failed preview does not erase the reference or block typing. Reopening after repair displays Login without rewriting the source.

### MD-088 Respect the local preview boundary

- **Priority** P1
- **Area** Previews
- **Environment** Desktop

**Setup and test data**

A test folder contains Notes.md and local.png. Its parent contains a different outside.png. Use one image reference for ./local.png and one for ../outside.png.

**Steps**

1. Open Formatted while offline and inspect both images.
2. Edit a paragraph, save and inspect Source.

**Expected result**

Only the in-folder image renders through local preview. Both link destinations remain intact and the paragraph edit saves.

### MD-089 Export Source without converting it

- **Priority** P0
- **Area** Packaging
- **Environment** Desktop

**Setup and test data**

Save Implementation Plan.md with a pipe table containing !\[A\](shots/a.png). Put a valid image at that path.

**Steps**

1. In Source add UNSAVED and choose Export package to an empty folder.
2. Compare the export with the buffer and the original on disk.

**Expected result**

Implementation\_Plan/Implementation Plan.md retains table syntax and UNSAVED. Only the image destination changes to img/image-1.png. Original bytes and unsaved status are unchanged.

### MD-090 Export an untitled draft

- **Priority** P0
- **Area** Packaging
- **Environment** Desktop

**Setup and test data**

Untitled Markdown file with a staged clipboard image and text FIRST.

**Steps**

1. Export package into an empty folder before saving.
2. Open the exported copy in another profile. Back in the original, press Ctrl+S and cancel.

**Expected result**

Untitled/Untitled.md renders FIRST and the image from img. Export does not silently bind the original to the copy. Save still asks for a path.

### MD-091 Resolve ambiguous basenames

- **Priority** P1
- **Area** Packaging
- **Environment** Desktop

**Setup and test data**

Source has three inline images in order from a/shot.png, b/shot.png and a/shot.png. The two files have visibly different contents.

**Steps**

1. Export, inspect img and compare both copied files by hash.
2. Open the package in an independent folder.

**Expected result**

Exactly two image files exist. The first and last references share the same target. The middle target points to the second image.

### MD-092 Rewrite a shared image definition once

- **Priority** P1
- **Area** Packaging
- **Environment** Desktop

**Setup and test data**

Use !\[Preview\]\[shot\] and \[Open\]\[shot\] with a separate definition \[shot\]: shots/test.png and a matching image.

**Steps**

1. Export from Source. Inspect references and definition in the copy.
2. Move the package and follow the rewritten path on disk.

**Expected result**

Both references still use shot. The single definition targets a single matching file under img. The original definition is unchanged.

### MD-093 Keep titles and literal examples

- **Priority** P1
- **Area** Packaging
- **Environment** Desktop

**Setup and test data**

Source contains !\[A\](\<shots/a b.png\> "Title"), a remote HTTPS image and a fenced Markdown example referencing missing.png. Only shots/a b.png exists locally.

**Steps**

1. Export from Source while offline. Compare the exported text with the buffer.
2. Inspect img and the copied image.

**Expected result**

Only the real local destination changes. Title, remote URL and fenced example stay literal. Exactly one image is copied.

### MD-094 Avoid replacing an existing package

- **Priority** P0
- **Area** Packaging
- **Environment** Desktop

**Setup and test data**

Active file Plan.md. Destination already contains Plan/keep.txt with sentinel KEEP.

**Steps**

1. Choose Export package into that destination.
2. Check the existing folder and retry to a fresh destination.

**Expected result**

The conflict points to another location. The old folder still contains only keep.txt with KEEP. The retry publishes a complete Plan folder.

### MD-095 Roll back a missing asset

- **Priority** P0
- **Area** Packaging
- **Environment** Desktop

**Setup and test data**

Saved Plan.md references valid.png and missing.png in the same folder. Only valid.png exists. Destination contains an unrelated sentinel file.

**Steps**

1. Export, inspect the destination including hidden items, then supply missing.png and retry.

**Expected result**

The first attempt reports the missing local asset. No final folder or staging directory remains. The sentinel survives. Retry publishes both images.

### MD-096 Resolve relative images in an untitled file

- **Priority** P1
- **Area** Packaging
- **Environment** Desktop

**Setup and test data**

Untitled Source contains !\[Pic\](./pic.png). Put pic.png in a test folder.

**Steps**

1. Try Export package before saving, then save as Notes.md beside pic.png.
2. Retry to an empty destination.

**Expected result**

The first attempt advises saving the untitled document or checking paths. The retry creates Notes/Notes.md with a valid image under img.

### MD-097 Cancel the destination picker

- **Priority** P1
- **Area** Packaging
- **Environment** Desktop

**Setup and test data**

Saved A.md with unsaved LATEST and a staged bitmap.

**Steps**

1. Choose Export package, cancel and check the active file and status.
2. Retry to a writable folder. Reopen the copy in another profile.

**Expected result**

Cancellation produces no alert or exported folder. LATEST and the bitmap remain unsaved in A.md and both appear in the exported copy.

### MD-098 Run out of space mid-export

- **Priority** P0
- **Area** Packaging
- **Environment** Isolated

**Setup and test data**

Use a disposable export volume with a 1 MiB quota. Plan.md references two 800 KiB PNGs. Record the original hashes.

**Steps**

1. Export onto the limited volume and inspect the directory.
2. Increase the quota to 4 MiB and retry.

**Expected result**

The first export leaves no partial Plan folder. Source hashes remain unchanged and the retry contains two byte-identical image copies.

### MD-099 Alternate modes under sustained edits

- **Priority** P1
- **Area** Stability
- **Environment** Desktop

**Setup and test data**

Start with # Run and an empty paragraph. Use a local automation harness or a numbered checklist of 100 cycles.

**Steps**

1. For each cycle append one numbered paragraph in Formatted, switch to Source and append the same number with suffix S, then switch back.
2. Save every tenth cycle and reopen after 100 cycles.

**Expected result**

All 200 markers occur once in sequence. The heading remains intact, every switch completes and no pane stays locked for more than 10 seconds on this small file.

### MD-100 Undo to the saved baseline

- **Priority** P1
- **Area** Source
- **Environment** Desktop

**Setup and test data**

Open a file containing a raw HTML comment and BASE in Source. The document starts clean.

**Steps**

1. Type NEW, pause one second and undo the insertion.
2. Wait one second, request New and quit. Relaunch Markdown Editor.

**Expected result**

Undo restores the exact saved buffer. New does not request a save. No obsolete draft appears after restart.

### MD-101 Fail to publish the attachment folder

- **Priority** P0
- **Area** Attachments
- **Environment** Desktop

**Setup and test data**

In a test folder place a regular file named wits-images beside A.md containing BASE. Record hashes for both files.

**Steps**

1. Paste a bitmap into A.md and Save. Check both original files.
2. Use Save As to an empty directory and reopen the new copy.

**Expected result**

The failed publication leaves both originals byte-identical. The bitmap remains in the draft and the new copy opens with its valid managed image.

### MD-102 Edit a long unbroken line

- **Priority** P1
- **Area** Source
- **Environment** Desktop

**Setup and test data**

Open a Source-only file with an HTML comment followed by a 100,000-character line of A between START and END.

**Steps**

1. Move to the end of the long line. Replace its last A with Z, undo, redo and save.
2. Compare the saved line length with the input and inspect its tail.

**Expected result**

Wrapping introduces no new line breaks. The count of A characters falls to 99,999. The line still begins with START and ends with ZEND.

## Both editors

### BX-001 Open both native formats from one entry point

- **Priority** P0
- **Area** Routing
- **Environment** Desktop

**Setup and test data**

In a clean Windows profile place Plan.md, Notes.markdown and Map.witsdoc in the same folder with distinct text.

**Steps**

1. Use Editor \> Open file for each file. Return home between opens.
2. Cancel the shared picker once, then use each Resume action.

**Expected result**

Both Markdown extensions route to Markdown Editor. Map opens Visual Editor. Cancellation is silent. Resume Markdown shows Notes and Resume Visual shows Map.

### BX-002 Keep unsaved content and shortcuts separate

- **Priority** P0
- **Area** Isolation
- **Environment** Desktop

**Setup and test data**

Open V.witsdoc with V0 and M.md with M0. Add V1 and M1 in their respective sessions.

**Steps**

1. Resume Visual and press Ctrl+S. Inspect both files externally.
2. Resume Markdown, undo M1 and redo it, then save.
3. Reopen both files.

**Expected result**

Only V changes on the first save. Markdown history affects M alone. Each reopened file contains exactly its own two markers.

### BX-003 Keep identical filenames in different folders distinct

- **Priority** P0
- **Area** Isolation
- **Environment** Desktop

**Setup and test data**

Place A/Plan.md and B/Plan.md in separate folders with markers A and B. Also create A/Plan.witsdoc with C.

**Steps**

1. Open each, pin A/Plan.md and switch between List and Grid.
2. Open each shortcut by folder and extension, then edit and save only B/Plan.md.

**Expected result**

Three independent shortcuts show the correct names and previews. Only A/Plan.md is pinned. The other two files retain A and C when B changes.

### BX-004 Show only the last saved preview

- **Priority** P1
- **Area** Library
- **Environment** Desktop

**Setup and test data**

Save a Markdown heading # PUBLIC and Visual text SHARED. Append PRIVATE at the beginning of each without saving.

**Steps**

1. Go to Editor home and switch to Grid. Inspect both previews.
2. Resume each editor, save and return to Grid.

**Expected result**

PUBLIC and SHARED initially appear without PRIVATE. After save each preview reflects its own latest content. Previewing does not discard either draft.

### BX-005 Repair a pinned shortcut

- **Priority** P1
- **Area** Library
- **Environment** Desktop

**Setup and test data**

Run separately for a saved .md and .witsdoc shortcut. Pin the file and move it in Explorer.

**Steps**

1. Open the old shortcut. Choose Locate file and cancel.
2. Retry Locate file with the moved file. Quit and relaunch.

**Expected result**

The old shortcut remains marked unavailable after cancellation. Successful location transfers its pin to one working entry, removes the stale path and persists across launch.

### BX-006 Remove a shortcut without deleting a file

- **Priority** P1
- **Area** Library
- **Environment** Desktop

**Setup and test data**

Pinned Visual and Markdown test files exist. Record their hashes.

**Steps**

1. Unpin the Visual entry. Remove both shortcuts through their action menus.
2. Restart the app and reopen both files with Open file.

**Expected result**

The removed entries are absent until reopened. Original paths and hashes are unchanged. Each file opens in its proper editor.

### BX-007 Keep pins beyond the recent list limit

- **Priority** P1
- **Area** Library
- **Environment** Desktop

**Setup and test data**

Empty test library. Create a pinned file P.witsdoc, then open 31 distinct numbered .md files in sequence.

**Steps**

1. Inspect Recent and Pinned after restarting.
2. Reopen P and then the newest Markdown file twice.

**Expected result**

The latest 30 Markdown paths and the older pin remain after initial loading. The oldest unpinned path drops out. Reopening paths never duplicates them.

### BX-008 Recover from unreadable shortcut metadata

- **Priority** P1
- **Area** Library
- **Environment** Isolated

**Setup and test data**

In a disposable WebView test profile set the wits-editor-library storage value to invalid JSON. Keep two valid native files.

**Steps**

1. Load Editor home, open and save each format and restart.

**Expected result**

The library starts usable with no malformed entry. Both files can be opened and saved. Two valid shortcuts survive restart.

### BX-009 Handle browser storage exhaustion

- **Priority** P1
- **Area** Library
- **Environment** Instrumented

**Setup and test data**

Stub localStorage.setItem for wits-editor-library to raise a quota error. Native folders remain writable.

**Steps**

1. Save one file in each editor and verify both from disk.
2. Restore storage, reopen each file and restart.

**Expected result**

A shortcut persistence warning is visible while storage fails. Both file saves succeed. Later updates clear the warning and shortcuts persist.

### BX-010 Recover two drafts in either order

- **Priority** P0
- **Area** Recovery
- **Environment** Isolated

**Setup and test data**

In a disposable profile create a Visual Board labeled V-DRAFT and Markdown containing M-DRAFT plus a pasted image. Wait for both draft files to update.

**Steps**

1. End only the test process. Restore Markdown first and save it. Restore Visual next and save it.
2. Repeat with new markers in the opposite order.

**Expected result**

Each editor offers only its own content and assets. Saving the first draft leaves the second available. Both saved files reopen correctly without prompts.

### BX-011 Discard one draft and retain the other

- **Priority** P0
- **Area** Recovery
- **Environment** Isolated

**Setup and test data**

Have two completed crash drafts in a test profile, with markers V and M.

**Steps**

1. Discard Visual recovery. Quit without opening Markdown.
2. Relaunch and enter both editors. Restore Markdown.

**Expected result**

No Visual draft returns. The untouched Markdown draft still offers M and saves successfully.

### BX-012 Prioritize pending recovery over a shortcut

- **Priority** P0
- **Area** Recovery
- **Environment** Desktop

**Setup and test data**

In separate trials for both formats, create a crash draft A and a Recent shortcut to a different saved file B of that format.

**Steps**

1. After relaunch open B from Recent before entering the editor any other way.
2. Restore A and save it separately, then reopen B.

**Expected result**

The unresolved draft is offered first. B never replaces A before the decision. Restored A has the correct identity and B stays unchanged.

### BX-013 Cancel after discarding the first editor

- **Priority** P0
- **Area** Quit
- **Environment** Isolated

**Setup and test data**

In an isolated profile both sessions have unsaved V and M markers and completed drafts.

**Steps**

1. Request Quit. Choose Discard for Visual, then Cancel for Markdown.
2. Resume both and inspect contents. End the test process and relaunch.
3. Restore both drafts.

**Expected result**

The cancelled quit leaves the window open with V and M intact. Neither recovery draft was cleared before both sessions agreed to quit.

### BX-014 Save one editor and discard the other

- **Priority** P0
- **Area** Quit
- **Environment** Desktop

**Setup and test data**

Open saved V.witsdoc and M.md with text BASE. Add V-KEEP and M-DROP respectively.

**Steps**

1. Request Quit from the dashboard. Choose Save for Visual and Discard for Markdown.
2. Relaunch, enter both editors and inspect both files.

**Expected result**

V.witsdoc contains BASE and V-KEEP. M.md contains only BASE. Neither editor offers a discarded or already saved draft.

### BX-015 Abort closing on the second save failure

- **Priority** P0
- **Area** Quit
- **Environment** Isolated

**Setup and test data**

Open both saved formats. Append V1 and M1, then block writes only in the Markdown file’s test folder.

**Steps**

1. Request Quit and choose Save twice. Inspect both disk files and resume Markdown.
2. Save As to a new writable path and quit again.

**Expected result**

The app stays open with an actionable Markdown error. V1 is saved once. M1 remains available in memory and the new file. The old Markdown file is intact.

### BX-016 Cancel an untitled close picker

- **Priority** P0
- **Area** Quit
- **Environment** Desktop

**Setup and test data**

Both editors contain unsaved, untitled work. Start on the dashboard.

**Steps**

1. Request Quit. Choose Save for Visual and cancel the picker.
2. Resume each document. Repeat Quit, save both to separate paths and reopen.

**Expected result**

The cancelled save stops closing before a second prompt can discard anything. Both drafts remain editable. The next quit saves each to the correct format.

### BX-017 Switch sessions after sleep and resume

- **Priority** P1
- **Area** Stability
- **Environment** Desktop

**Setup and test data**

A Visual Board and a Markdown Source file each have an unsaved unique marker. Use a test PC with sleep enabled.

**Steps**

1. Suspend Windows for two minutes and wake it. Resume each editor, append AWAKE and save.
2. Repeat three times and reopen both files.

**Expected result**

Each file retains its own marker and exactly three AWAKE additions. No stuck modal, duplicate shortcut or stale session takes input.

### BX-018 Exercise fast navigation and focus

- **Priority** P1
- **Area** Stability
- **Environment** Desktop

**Setup and test data**

One unsaved Visual document and one unsaved Formatted Markdown document. Both contain three paragraphs.

**Steps**

1. Open the slash menu, visit Editor home and resume the other editor. Repeat 50 times, alternating editors.
2. At each return type the cycle number on a new line. Save and reopen both files.

**Expected result**

Each file contains its own 25 cycle numbers exactly once. No menu from the other session obscures typing. A single Ctrl+S triggers one save.

### BX-019 Retain edits across theme changes

- **Priority** P1
- **Area** Appearance
- **Environment** Desktop

**Setup and test data**

Both editors have an unsaved code block and a distinct final paragraph. Use light and dark appearance settings.

**Steps**

1. Switch appearance while moving between both sessions. Select text, open a block menu and type in each theme.
2. Save and reopen both files.

**Expected result**

Text, caret, selection, code and menu focus remain distinguishable in both themes. No content is lost and changing appearance alone produces no document edits.

### BX-020 Copy and reveal Unicode paths

- **Priority** P1
- **Area** Library
- **Environment** Desktop

**Setup and test data**

Save both file types under a test folder called 東京 Notes with a space in each filename.

**Steps**

1. Use Copy as path for each entry and paste into a plain-text field.
2. Use Open in File Explorer from the corresponding menu.

**Expected result**

The full copied path preserves Unicode, spaces and extension without an internal path prefix. Explorer selects the matching file for each shortcut.

### BX-021 Handle failed clipboard access

- **Priority** P1
- **Area** Library
- **Environment** Instrumented

**Setup and test data**

Test profile with an existing Visual and Markdown shortcut. Simulate rejected clipboard text writes.

**Steps**

1. Choose Copy as path on each entry while writes are rejected.
2. Restore permission, copy again and paste into a text field.

**Expected result**

Each rejection produces one readable error without a false copy confirmation. Neither shortcut changes. Retry copies the exact chosen path.

### BX-022 Avoid writing to the wrong document under delay

- **Priority** P0
- **Area** Isolation
- **Environment** Instrumented

**Setup and test data**

Two saved files with different names. In a test build hold the native open response for a third Visual file.

**Steps**

1. Start opening the third file. Try switching to Markdown and pressing Ctrl+S during the delay.
2. Release the open, then deliberately edit and save the third file.
3. Inspect all three paths.

**Expected result**

The pending operation prevents conflicting actions. Only the third file receives the deliberate edit. Neither earlier document changes.

### BX-023 Use a screen reader to navigate editor controls

- **Priority** P1
- **Area** Accessibility
- **Environment** Isolated

**Setup and test data**

Windows Narrator enabled in an isolated profile. One file of each type with unsaved work.

**Steps**

1. Navigate file actions with Tab. In Markdown switch modes and listen for selected state. In Visual select text and inspect formatting control names.
2. Request Quit, listen to the active prompt and press Escape.

**Expected result**

Actions have distinct spoken names. The selected Markdown mode and active prompt are identifiable. Escape cancels the close and focus returns to usable controls.
