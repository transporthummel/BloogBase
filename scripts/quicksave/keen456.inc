; Keen 4-6 v1.4 EGA, Keen 4/5 v1.4 GT and Keen 6 v1.5: what the QuickSave
; patch calls and where it goes. Assemble with /dEP=4, /dEP=5 or /dEP=6, and /dGTREL=1 for the GT
; release, /dEP=6 /dV15=1 for Keen 6 v1.5 (both Borland C++ 3.1 and its
; library). /dCGA=1 as well for the CGA builds of v1.4 and of Keen 6 v1.5.
; Source mods, at the addresses of their own builds: /dEP=4 /dRTTS=1 for Return
; to the Shadowlands v1.8, /dEP=4 /dAREALM=1 for Atroxian Realm v1.4 (both
; Borland C++ 3.1), /dEP=4 /dKDGOLD=1 for Keen Dreams Gold Edition of
; 2026-05-31 and /dKDGOLD=2 for that of 2027-01-02 (Borland C++ 3.0 with its
; own library), /dEP=5 /dOSI=1 for
; Operation Station Infiltration v1.4 (from the debug information in its
; OSI.EXE, there's no source for that one), /dEP=5 /dDARKALE=1 for DarkAle's
; New Keen 5 Levelpack v1.1 (the same way, from its RCK5.EXE).
farcall macro o, s
        db      9Ah
        dw      o, s
endm
farjmp macro o, s
        db      0EAh
        dw      o, s
endm
; Skater Squirrel's Cherry Cake Caper (/dEP=4 /dSKATER=1) is Keen 4 v1.4 EGA
; with a patch file that leaves only Esc in CheckKeys' test, moves the panel
; call and runs a routine of its own after every load.
IFDEF RTTS
GAMESIZE    equ 41          ; its build doesn't align the structs' words
ELSE
GAMESIZE    equ 42
ENDIF
IFDEF KDGOLD
ESCONLY     equ 1           ; QCond goes in place of the Esc compare
ENDIF
IFDEF SKATER
ESCONLY     equ 1
S_LOADRULE  equ 1931h
O_LOADRULE  equ 081Eh
ENDIF
IFDEF DARKALE
O_OPEN      equ 1D4Ah
O_WRITE     equ 1470h
O_READ      equ 1ECDh
O_CLOSE     equ 026Dh
LASTSCAN    equ 9BA3h
GAME5       equ 0DF30h
PRINTX      equ 9B95h
SAVEHOOK    equ 0DF62h
LOADHOOK    equ 0DF5Eh
LOADEDGAME  equ 9B99h
ABORTGAME   equ 0BC8Dh
S_US1       equ 1A40h
O_QCOND     equ 108Ch
O_US1LIMIT  equ 1149h
O_GIVESAVE  equ 0138h
S_IN        equ 156Eh
O_QPANEL    equ 06D2h
O_INLIMIT   equ 0797h
O_CLEARKEYS equ 08ABh
S_PANEL     equ 1B97h
O_PANEL     equ 2584h
S_CA        equ 13B5h
O_UPLEVEL   equ 14C0h
O_DOWNLEVEL equ 14E0h
S_PLAY      equ 06CDh
O_HOOK      equ 0DA7h
O_PANELCALL equ 0DC9h
O_SKIP      equ 0E6Ch
ELSE
IFDEF CGA
IF EP EQ 4
O_OPEN      equ 1D56h
O_WRITE     equ 147Ch
O_READ      equ 1ED9h
O_CLOSE     equ 026Dh
LASTSCAN    equ 0A4C9h
GAME5       equ 0E75Ah
PRINTX      equ 0A4BFh
SAVEHOOK    equ 0E78Ch
LOADHOOK    equ 0E788h
LOADEDGAME  equ 0A4C3h
ABORTGAME   equ 0C355h
S_US1       equ 1712h
O_QCOND     equ 106Fh
O_US1LIMIT  equ 1140h
O_GIVESAVE  equ 0138h
S_IN        equ 1253h
O_QPANEL    equ 06CCh
O_INLIMIT   equ 0791h
O_CLEARKEYS equ 08A5h
S_PANEL     equ 1869h
O_PANEL     equ 2534h
S_CA        equ 10C5h
O_UPLEVEL   equ 120Ah
O_DOWNLEVEL equ 122Ah
S_PLAY      equ 0502h
O_HOOK      equ 0D9Dh
O_PANELCALL equ 0DBFh
O_SKIP      equ 0E62h
ENDIF
IF EP EQ 5
O_OPEN      equ 1D56h
O_WRITE     equ 147Ch
O_READ      equ 1ED9h
O_CLOSE     equ 026Dh
LASTSCAN    equ 9AFBh
GAME5       equ 0DE8Eh
PRINTX      equ 9AF1h
SAVEHOOK    equ 0DEC0h
LOADHOOK    equ 0DEBCh
LOADEDGAME  equ 9AF5h
ABORTGAME   equ 0B987h
S_US1       equ 17FAh
O_QCOND     equ 1079h
O_US1LIMIT  equ 114Ah
O_GIVESAVE  equ 0142h
S_IN        equ 133Ch
O_QPANEL    equ 06C6h
O_INLIMIT   equ 078Bh
O_CLEARKEYS equ 089Fh
S_PANEL     equ 1951h
O_PANEL     equ 253Eh
S_CA        equ 11AEh
O_UPLEVEL   equ 1204h
O_DOWNLEVEL equ 1224h
S_PLAY      equ 04FCh
O_HOOK      equ 0DA8h
O_PANELCALL equ 0DCAh
O_SKIP      equ 0E6Dh
ENDIF
IF EP EQ 6
IFDEF V15
O_OPEN      equ 30C3h
O_WRITE     equ 3B76h
O_READ      equ 36C2h
O_CLOSE     equ 2CADh
LASTSCAN    equ 0A789h
GAME5       equ 0EBDCh
PRINTX      equ 0A77Fh
SAVEHOOK    equ 0EC0Eh
LOADHOOK    equ 0EC0Ah
LOADEDGAME  equ 0A783h
ABORTGAME   equ 0C617h
S_US1       equ 16DDh
O_QCOND     equ 1059h
O_US1LIMIT  equ 112Ah
O_GIVESAVE  equ 0136h
S_IN        equ 121Fh
O_QPANEL    equ 0678h
O_INLIMIT   equ 071Eh
O_CLEARKEYS equ 0839h
S_PANEL     equ 1840h
O_PANEL     equ 24DCh
S_CA        equ 109Ah
O_UPLEVEL   equ 11D0h
O_DOWNLEVEL equ 11ECh
S_PLAY      equ 053Dh
O_HOOK      equ 0D44h
O_PANELCALL equ 0D66h
O_SKIP      equ 0E09h
ELSE
O_OPEN      equ 1D56h
O_WRITE     equ 147Ch
O_READ      equ 1ED9h
O_CLOSE     equ 026Dh
LASTSCAN    equ 0A707h
GAME5       equ 0EB58h
PRINTX      equ 0A6FDh
SAVEHOOK    equ 0EB8Ah
LOADHOOK    equ 0EB86h
LOADEDGAME  equ 0A701h
ABORTGAME   equ 0C593h
S_US1       equ 16FAh
O_QCOND     equ 1071h
O_US1LIMIT  equ 1142h
O_GIVESAVE  equ 013Ah
S_IN        equ 1227h
O_QPANEL    equ 06D0h
O_INLIMIT   equ 0795h
O_CLEARKEYS equ 08A9h
S_PANEL     equ 1851h
O_PANEL     equ 2536h
S_CA        equ 109Ah
O_UPLEVEL   equ 11FEh
O_DOWNLEVEL equ 121Eh
S_PLAY      equ 04FCh
O_HOOK      equ 0D5Eh
O_PANELCALL equ 0D80h
O_SKIP      equ 0E23h
ENDIF
ENDIF
ELSE
IFDEF OSI
O_OPEN      equ 2578h
O_WRITE     equ 2E9Fh
O_READ      equ 2B77h
O_CLOSE     equ 2180h
LASTSCAN    equ 71D4h
GAME5       equ 0ECC3h      ; Games (EBF1h) + 5 * 42
PRINTX      equ 9B9Fh       ; not its PrintX: the mod checks for Keen 5's
SAVEHOOK    equ 0ECF5h
LOADHOOK    equ 0ECF1h
LOADEDGAME  equ 9F19h
ABORTGAME   equ 0C2D1h
S_US1       equ 1CA6h
O_QCOND     equ 0F4Fh
O_US1LIMIT  equ 100Ah
O_GIVESAVE  equ 0138h
S_IN        equ 1B1Ah
S_QPANEL    equ 1748h       ; as for the other source mods
O_QPANEL    equ 04A0h       ; VW_DrawSprite
O_INLIMIT   equ 0543h       ; VW_Hlin
O_CLEARKEYS equ 0727h
S_PANEL     equ 1DE5h
O_PANEL     equ 1FCAh
S_CA        equ 158Ch
O_UPLEVEL   equ 1543h
O_DOWNLEVEL equ 155Dh
S_PLAY      equ 1000h
O_HOOK      equ 103Dh
O_PANELCALL equ 105Fh
O_SKIP      equ 10FFh
ELSE
IFDEF KDGOLD
O_OPEN      equ 2F17h
O_WRITE     equ 3B4Dh
O_READ      equ 3526h
O_CLOSE     equ 2B7Bh
O_BOSS      equ 0363h       ; CheckKeys: the jump over the boss key (F9)
O_HOOK      equ 03F7h       ; CheckKeys: the Esc test, the panel's only key
O_PANELCALL equ 040Bh
IF KDGOLD EQ 2
LASTSCAN    equ 0E124h
GAME5       equ 0E736h      ; Games (E664h) + 5 * 42
PRINTX      equ 0E780h
SAVEHOOK    equ 0E768h
LOADHOOK    equ 0E764h
LOADEDGAME  equ 0E7BEh
ABORTGAME   equ 0E7C0h
S_US1       equ 1CADh
O_QCOND     equ 1190h
O_US1LIMIT  equ 124Dh
O_GIVESAVE  equ 0146h
S_IN        equ 1AB1h
S_QPANEL    equ 1735h
O_QPANEL    equ 0390h
O_INLIMIT   equ 043Ch
O_CLEARKEYS equ 0746h
S_PANEL     equ 1E14h
O_PANEL     equ 2FA0h
S_CA        equ 1611h
O_UPLEVEL   equ 0CC4h
O_DOWNLEVEL equ 0CE0h
S_PLAY      equ 0760h
ELSE
LASTSCAN    equ 0E0A6h
GAME5       equ 0E6B8h      ; Games (E5E6h) + 5 * 42
PRINTX      equ 0E702h
SAVEHOOK    equ 0E6EAh
LOADHOOK    equ 0E6E6h
LOADEDGAME  equ 0E740h
ABORTGAME   equ 0E742h
S_US1       equ 1CAAh
O_QCOND     equ 118Ch
O_US1LIMIT  equ 1249h
O_GIVESAVE  equ 0142h
S_IN        equ 1AAEh
S_QPANEL    equ 1732h       ; ID_VW_TEXT, as for the other source mods
O_QPANEL    equ 038Ch       ; VW_DrawSprite
O_INLIMIT   equ 0438h       ; VW_Hlin
O_CLEARKEYS equ 0742h
S_PANEL     equ 1E11h
O_PANEL     equ 2F9Ch
S_CA        equ 160Eh
O_UPLEVEL   equ 0CC0h
O_DOWNLEVEL equ 0CDCh
S_PLAY      equ 075Eh
ENDIF
ELSE
IFDEF AREALM
O_OPEN      equ 259Dh
O_WRITE     equ 2EC4h
O_READ      equ 2B9Ch
O_CLOSE     equ 21A5h
LASTSCAN    equ 73B2h
GAME5       equ 0E41Eh      ; Games (E34Ch) + 5 * 42
PRINTX      equ 0A333h
SAVEHOOK    equ 0E450h
LOADHOOK    equ 0E44Ch
LOADEDGAME  equ 0A337h
ABORTGAME   equ 0C3DCh
S_US1       equ 199Ah
O_QCOND     equ 0F8Dh
O_US1LIMIT  equ 1048h
O_GIVESAVE  equ 0140h
S_IN        equ 180Fh
S_QPANEL    equ 1435h       ; ID_VW_TEXT, as for Return to the Shadowlands
O_QPANEL    equ 04D8h       ; VW_DrawSprite
O_INLIMIT   equ 057Bh       ; VW_Hlin
O_CLEARKEYS equ 071Fh
S_PANEL     equ 1ADDh
O_PANEL     equ 201Ah
S_CA        equ 12D9h
O_UPLEVEL   equ 1134h
O_DOWNLEVEL equ 114Eh
S_PLAY      equ 0D0Fh
O_HOOK      equ 1841h       ; CK_CheckKeys
O_PANELCALL equ 1863h
O_SKIP      equ 18FDh
ELSE
IFDEF RTTS
O_OPEN      equ 316Eh
O_WRITE     equ 3C89h
O_READ      equ 376Dh
O_CLOSE     equ 2D17h
LASTSCAN    equ 0C082h
GAME5       equ 0E31Dh      ; Games (E250h) + 5 * 41
PRINTX      equ 0E366h
SAVEHOOK    equ 0E34Eh
LOADHOOK    equ 0E34Ah
LOADEDGAME  equ 0E39Eh
ABORTGAME   equ 0E3A0h
S_US1       equ 1997h
O_QCOND     equ 106Ch
O_US1LIMIT  equ 112Bh
O_GIVESAVE  equ 014Ah
S_IN        equ 14E4h
S_QPANEL    equ 1D61h       ; ID_VW_TEXT: ID_IN has no IN_LatchButtons here
O_QPANEL    equ 0522h       ; VW_DrawSprite
O_INLIMIT   equ 05CAh       ; VW_Hlin
O_CLEARKEYS equ 0783h
S_PANEL     equ 1AE8h
O_PANEL     equ 253Eh
S_CA        equ 132Dh
O_UPLEVEL   equ 14E4h
O_DOWNLEVEL equ 14FEh
S_PLAY      equ 06E3h
O_HOOK      equ 0CA5h
O_PANELCALL equ 0CC7h
O_SKIP      equ 0D72h
ELSE
IFDEF V15
O_OPEN      equ 3131h
O_WRITE     equ 3BE4h
O_READ      equ 3730h
O_CLOSE     equ 2D1Bh
LASTSCAN    equ 0C3AAh
GAME5       equ 0E7D0h
PRINTX      equ 0E81Ah
SAVEHOOK    equ 0E802h
LOADHOOK    equ 0E7FEh
LOADEDGAME  equ 0E854h
ABORTGAME   equ 0E856h
S_US1       equ 18CFh
O_QCOND     equ 107Ch
O_US1LIMIT  equ 1139h
O_GIVESAVE  equ 013Ch
S_IN        equ 1403h
O_QPANEL    equ 0672h
O_INLIMIT   equ 0718h
O_CLEARKEYS equ 0833h
S_PANEL     equ 1A33h
O_PANEL     equ 2522h
S_CA        equ 1254h
O_UPLEVEL   equ 146Ah
O_DOWNLEVEL equ 1486h
S_PLAY      equ 06D6h
O_HOOK      equ 0D42h               ; no stack frame in CheckKeys: 3 bytes earlier
O_PANELCALL equ 0D64h
O_SKIP      equ 0E07h
ELSE
IFNDEF GTREL
O_OPEN      equ 1D8Dh       ; the C library, at the start of the image
O_WRITE     equ 14B3h
O_READ      equ 1F10h
O_CLOSE     equ 026Dh
IF EP EQ 4
LASTSCAN    equ 0A545h
GAME5       equ 0E7D0h      ; Games[5]: signature, oldtest, present, name[33]
PRINTX      equ 0A537h
SAVEHOOK    equ 0E802h      ; USL_SaveGame
LOADHOOK    equ 0E7FEh      ; USL_LoadGame
LOADEDGAME  equ 0A53Bh
ABORTGAME   equ 0C62Fh
S_US1       equ 1931h       ; ID_US_1_TEXT
S_QCOND     equ 1D06h       ; ID_VW_TEXT: Episode 58 uses US_CenterSaveWindow
O_QCOND     equ 04D1h       ; VW_DrawSprite
O_US1LIMIT  equ 057Dh       ; VW_Hlin
O_GIVESAVE  equ 0144h       ; USL_GiveSaveName
S_IN        equ 1460h       ; ID_IN_TEXT
O_QPANEL    equ 06CFh       ; IN_ClearButtonLatch
O_INLIMIT   equ 0797h
O_CLEARKEYS equ 08A8h       ; IN_ClearKeysDown
S_PANEL     equ 1A89h
O_PANEL     equ 2582h       ; US_ControlPanel
S_CA        equ 12A6h
O_UPLEVEL   equ 14CDh       ; CA_UpLevel
O_DOWNLEVEL equ 14EDh       ; CA_DownLevel
S_PLAY      equ 06BDh       ; CK_PLAY_TEXT
O_HOOK      equ 0DA6h       ; CheckKeys: the F2-F7/Esc test
IFDEF SKATER
O_PANELCALL equ 0DC0h
ELSE
O_PANELCALL equ 0DC8h       ; CheckKeys: the call of US_ControlPanel
ENDIF
O_SKIP      equ 0E6Bh       ; CheckKeys: after the control panel block
ENDIF
IF EP EQ 5
LASTSCAN    equ 9BADh
GAME5       equ 0DF3Ah
PRINTX      equ 9B9Fh
SAVEHOOK    equ 0DF6Ch
LOADHOOK    equ 0DF68h
LOADEDGAME  equ 9BA3h
ABORTGAME   equ 0BC97h
S_US1       equ 1A2Bh
O_QCOND     equ 1096h
O_US1LIMIT  equ 1153h
O_GIVESAVE  equ 0142h
S_IN        equ 155Ah
O_QPANEL    equ 06CCh
O_INLIMIT   equ 0794h
O_CLEARKEYS equ 08A5h
S_PANEL     equ 1B83h
O_PANEL     equ 257Eh
S_CA        equ 13A0h
O_UPLEVEL   equ 14CAh
O_DOWNLEVEL equ 14EAh
S_PLAY      equ 06B9h
O_HOOK      equ 0DA1h
O_PANELCALL equ 0DC3h
O_SKIP      equ 0E66h
ENDIF
IF EP EQ 6
LASTSCAN    equ 0A6D3h
GAME5       equ 0EB20h
PRINTX      equ 0A6C5h
SAVEHOOK    equ 0EB52h
LOADHOOK    equ 0EB4Eh
LOADEDGAME  equ 0A6C9h
ABORTGAME   equ 0C7BDh
S_US1       equ 18F8h
O_QCOND     equ 1098h
O_US1LIMIT  equ 1155h
O_GIVESAVE  equ 0144h
S_IN        equ 1413h
S_QPANEL    equ 1CF7h       ; ID_VW_TEXT: Keen 14 uses IN_ClearButtonLatch
O_QPANEL    equ 04DBh       ; VW_DrawSprite
O_INLIMIT   equ 0587h       ; VW_Hlin
O_CLEARKEYS equ 08A9h
S_PANEL     equ 1A50h
O_PANEL     equ 2580h
S_CA        equ 125Ah
O_UPLEVEL   equ 14BEh
O_DOWNLEVEL equ 14DEh
S_PLAY      equ 069Ah
O_HOOK      equ 0D6Ah
O_PANELCALL equ 0D8Ch
O_SKIP      equ 0E2Fh
ENDIF
ELSE
O_OPEN      equ 3172h
O_WRITE     equ 3CAAh
O_READ      equ 3771h
O_CLOSE     equ 2D1Bh
IF EP EQ 4
LASTSCAN    equ 0A5C7h
GAME5       equ 0E852h
PRINTX      equ 0A5B9h
SAVEHOOK    equ 0E884h
LOADHOOK    equ 0E880h
LOADEDGAME  equ 0A5BDh
ABORTGAME   equ 0C6B1h
S_US1       equ 1985h
O_QCOND     equ 106Eh
O_US1LIMIT  equ 112Bh
O_GIVESAVE  equ 0138h
S_IN        equ 14B4h
O_QPANEL    equ 06DDh
O_INLIMIT   equ 07A5h
O_CLEARKEYS equ 08B6h
S_PANEL     equ 1ADAh
O_PANEL     equ 2580h
S_CA        equ 12FCh
O_UPLEVEL   equ 14AFh
O_DOWNLEVEL equ 14CFh
S_PLAY      equ 0715h
O_HOOK      equ 0DA4h
O_PANELCALL equ 0DC6h
O_SKIP      equ 0E69h
ENDIF
IF EP EQ 5
LASTSCAN    equ 9C2Fh
GAME5       equ 0DFBCh
PRINTX      equ 9C21h
SAVEHOOK    equ 0DFEEh
LOADHOOK    equ 0DFEAh
LOADEDGAME  equ 9C25h
ABORTGAME   equ 0BD19h
S_US1       equ 1A87h
O_QCOND     equ 106Ch
O_US1LIMIT  equ 1129h
O_GIVESAVE  equ 0136h
S_IN        equ 15B6h
O_QPANEL    equ 06DCh
O_INLIMIT   equ 07A4h
O_CLEARKEYS equ 08B5h
S_PANEL     equ 1BDCh
O_PANEL     equ 257Ch
S_CA        equ 13FEh
O_UPLEVEL   equ 14AEh
O_DOWNLEVEL equ 14CEh
S_PLAY      equ 0710h
O_HOOK      equ 0DAFh
O_PANELCALL equ 0DD1h
O_SKIP      equ 0E74h
ENDIF
ENDIF
ENDIF
ENDIF
ENDIF
ENDIF
ENDIF
ENDIF
ENDIF
IFNDEF S_QCOND
S_QCOND     equ S_US1       ; the segment QCond and QuickSave are in
ENDIF
IFNDEF S_QPANEL
S_QPANEL    equ S_IN        ; the segment QPanel is in
ENDIF
