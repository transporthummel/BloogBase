; Keen 4-6 v1.4 EGA, segment CK_PLAY_TEXT: hooks in CheckKeys.
include KEEN456.INC
code segment byte public 'CODE'
assume cs:code, ds:code, ss:code
IFDEF SKATER
        org     O_HOOK                   ; the Esc compare; its je follows
        farcall O_QCOND, S_QCOND          ; qcond
        org     O_PANELCALL
        farcall O_QPANEL, S_QPANEL        ; qpanel instead of US_ControlPanel
ELSE
IFDEF KDGOLD
        org     O_BOSS
        db      0EBh                    ; jmp instead of jz: no boss key
        org     O_HOOK
        farcall O_QCOND, S_QCOND          ; qcond; the je and jmp follow
        org     O_PANELCALL
        farcall O_QPANEL, S_QPANEL        ; qpanel instead of US_ControlPanel
ELSE
        org     O_HOOK                   ; the F2-F7/Esc test, 24 bytes
        farcall O_QCOND, S_QCOND          ; qcond
        or      ax,ax
        jnz     short body
        jmp     near ptr skip
        db      90h,90h,90h,90h,90h,90h,90h,90h,90h,90h,90h,90h
body:                                   ; VW_FixRefreshBuffer, StopMusic
        org     O_PANELCALL
        farcall O_QPANEL, S_QPANEL            ; qpanel instead of US_ControlPanel
        org     O_SKIP
skip    label near
ENDIF
ENDIF
code ends
end
