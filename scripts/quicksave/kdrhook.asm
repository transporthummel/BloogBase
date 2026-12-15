; Keen Dreams v1.93 and v1.13, segment KD_PLAY_TEXT: hooks in CheckKeys.
include KDREAMS.INC
code segment byte public 'CODE'
assume cs:code, ds:code, ss:code
IFDEF ESCONLY
        org     O_ESC                   ; the Esc compare; its jne follows
        farcall O_QCOND, S_US           ; qcond
ELSE
        org     O_HOOK                  ; the F1-F7/Esc test, 21 bytes
        farcall O_QCOND, S_US           ; qcond
        or      ax,ax
        db      75h, O_BODY - (O_HOOK + 9)      ; jnz short body
        db      0E9h                            ; jmp near skip, written out:
        dw      O_SKIP - (O_HOOK + 12)          ; TASM would shorten it
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
ENDIF
        org     O_PANELCALL
        farcall O_QPANEL, S_VW          ; qpanel instead of US_ControlPanel
code ends
end
