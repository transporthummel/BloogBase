; Keen Dreams v1.93 and v1.13: what the QuickSave patch calls and where it goes.
farcall macro o, s
        db      9Ah
        dw      o, s
endm
farjmp macro o, s
        db      0EAh
        dw      o, s
endm
; Assemble with /dVER=193 or /dVER=113; /dVER=113 /dESCONLY=1 for The Grand
; Intelligence Gold, whose patch file turns the F1-F7 test off.
GAMESIZE    equ 40
IF VER EQ 193
LASTSCAN    equ 0E3D5h
GAME6       equ 0E8D4h      ; Games[6]: signature[4], present, name[33]
SAVEHOOK    equ 0E908h      ; USL_SaveGame
LOADHOOK    equ 0E90Ch      ; USL_LoadGame
LOADEDGAME  equ 0E7E2h
ABORTGAME   equ 0E7DAh
S_US        equ 114Bh       ; ID_US_TEXT
O_QCOND     equ 1888h       ; US_CenterSaveWindow, never called
O_USLIMIT   equ 1947h       ; the function after US_RestoreSaveWindow
O_GIVESAVE  equ 014Bh       ; USL_GiveSaveName
O_PANEL     equ 3F75h       ; US_ControlPanel
S_VW        equ 0BF6h       ; ID_VW_TEXT
O_QPANEL    equ 037Ah       ; VW_DrawSprite, never called
O_VWLIMIT   equ 041Eh
S_IN        equ 0F35h
O_CLEARKEYS equ 070Bh       ; IN_ClearKeysDown
S_CA        equ 0A7Eh
O_UPLEVEL   equ 11E4h       ; CA_UpLevel
O_DOWNLEVEL equ 11FFh       ; CA_DownLevel
O_OPEN      equ 187Ah
O_WRITE     equ 0E85h
O_READ      equ 1A15h
O_CLOSE     equ 026Dh
S_PLAY      equ 039Fh       ; KD_PLAY_TEXT
O_HOOK      equ 006Eh       ; CheckKeys: the F1-F7/Esc test, 21 bytes
O_BODY      equ 0083h       ; CheckKeys: the control panel block
O_PANELCALL equ 00A8h       ; CheckKeys: the call of US_ControlPanel
O_SKIP      equ 00DBh       ; CheckKeys: after the block
ENDIF
IF VER EQ 113
LASTSCAN    equ 0E485h
GAME6       equ 0E984h
SAVEHOOK    equ 0E9B8h
LOADHOOK    equ 0E9BCh
LOADEDGAME  equ 0E892h
ABORTGAME   equ 0E88Ah
S_US        equ 11FAh
O_QCOND     equ 1C8Ch
O_USLIMIT   equ 1D4Bh
O_GIVESAVE  equ 0145h
O_PANEL     equ 4379h
S_VW        equ 0CA5h
O_QPANEL    equ 0374h
O_VWLIMIT   equ 0418h
S_IN        equ 0FE4h
O_CLEARKEYS equ 0705h
S_CA        equ 0B2Dh
O_UPLEVEL   equ 11DEh
O_DOWNLEVEL equ 11F9h
O_OPEN      equ 1DAAh
O_WRITE     equ 1313h
O_READ      equ 1F45h
O_CLOSE     equ 026Dh
S_PLAY      equ 044Dh
O_HOOK      equ 0078h
O_ESC       equ 0086h       ; CheckKeys: the Esc compare in it, 5 bytes
O_BODY      equ 008Dh
O_PANELCALL equ 00B2h
O_SKIP      equ 00E5h
ENDIF
