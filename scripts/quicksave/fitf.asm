; Foray in the Forest v2.0 and v2.0a (FITF-X.EXE and FITF-C.EXE alike): the
; mod has QuickSave (F5) and QuickLoad (F9) of its own, with its own rules.
; F6 does the same as its QuickSave key. Addresses from the FITF.MAP that
; comes with its source. /dVW=1 for the routine (segment 1C55, ID_VW_TEXT),
; without it the hook (segment 1734, CK_PLAY_TEXT).
farcall macro o, s
        db      9Ah
        dw      o, s
endm
LASTSCAN    equ 0D2CCh
QUICKSAVE   equ 4B59h           ; config.quicksavescan
QUICKLOAD   equ 4B5Ah           ; config.quickloadscan
S_VW        equ 1C55h
O_ISSAVE    equ 040Ch           ; VW_DrawSprite, never called
code segment byte public 'CODE'
assume cs:code, ds:code, ss:code
IFDEF VW
        org     O_ISSAVE
; far: the zero flag says whether the key pressed is a QuickSave key
issave:
        mov     al,byte ptr ds:[LASTSCAN]
        cmp     al,byte ptr ds:[QUICKSAVE]
        je      short done
        cmp     al,64                   ; F6
        jne     short done
        cmp     al,byte ptr ds:[QUICKLOAD] ; unless the player put QuickLoad on it
        jne     short yes
        or      al,al                   ; no: clears the zero flag
        retf
yes:    cmp     al,al
done:   retf
ELSE
        org     1DFEh                   ; CheckKeys: LastScan == config.quicksavescan
        farcall O_ISSAVE, S_VW
        db      90h,90h                 ; its jne follows
ENDIF
code ends
end
