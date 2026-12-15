; Keen 4-6 v1.4 EGA, segment ID_IN_TEXT: QPanel, in IN_ClearButtonLatch,
; LatchSndHook and IN_LatchButtons (IN_LatchButtons is never called); for
; Keen 6 v1.4 EGA and the source mods segment ID_VW_TEXT, in VW_DrawSprite.
include KEEN456.INC
code segment byte public 'CODE'
assume cs:code, ds:code, ss:code

        org     O_QPANEL
; far: called by CheckKeys in place of US_ControlPanel
qpanel:
        cmp     byte ptr ds:[LASTSCAN],67
        je      short quickload
        farjmp  O_PANEL, S_PANEL            ; US_ControlPanel
; as USL_DoLoadGame for slot 6, inside a cache level as the panel has one
quickload:
        push    si
        mov     ax,5
        push    ax
        farcall O_GIVESAVE, S_US1            ; USL_GiveSaveName
        add     sp,2
        mov     dx,32769                ; O_BINARY | O_RDONLY
        push    dx
        push    ax
        farcall O_OPEN, 0               ; open
        add     sp,4
        cmp     ax,-1
        je      short ldone
        mov     si,ax
        farcall O_UPLEVEL, S_CA            ; CA_UpLevel
        mov     ax,GAMESIZE
        push    ax
        mov     ax,GAME5
        push    ax
        push    si
        farcall O_READ, 0               ; read
        add     sp,6
        cmp     ax,GAMESIZE
        jne     short lbad
        push    si
        call    dword ptr ds:[LOADHOOK] ; LoadTheGame
        add     sp,2
        or      ax,ax
        jz      short lbad
        mov     word ptr ds:[LOADEDGAME],1
        mov     word ptr ds:[GAME5+6],1
IFDEF SKATER
        farcall O_LOADRULE, S_LOADRULE  ; the mod's, as after the panel's load
ENDIF
        jmp     short lclose
lbad:   mov     word ptr ds:[ABORTGAME],1
lclose: push    si
        farcall O_CLOSE, 0              ; close
        add     sp,2
        farcall O_DOWNLEVEL, S_CA            ; CA_DownLevel
ldone:  pop     si
        retf
qp_end:
        org     O_INLIMIT
limit   label near
code ends
end
