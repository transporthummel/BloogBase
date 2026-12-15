; Keen Dreams v1.93 and v1.13, segment ID_VW_TEXT: QPanel, in VW_DrawSprite (never called).
include KDREAMS.INC
code segment byte public 'CODE'
assume cs:code, ds:code, ss:code

        org     O_QPANEL
; far: called by CheckKeys in place of US_ControlPanel
qpanel:
        cmp     byte ptr ds:[LASTSCAN],67
        je      short quickload
        farjmp  O_PANEL, S_US           ; US_ControlPanel
; as USL_CtlDLButtonCustom for slot 7, inside a cache level as the panel has one
quickload:
        push    si
        mov     ax,6
        push    ax
        farcall O_GIVESAVE, S_US        ; USL_GiveSaveName
        add     sp,2
        mov     dx,32769                ; O_BINARY | O_RDONLY
        push    dx
        push    ax
        farcall O_OPEN, 0
        add     sp,4
        cmp     ax,-1
        je      short ldone
        mov     si,ax
        farcall O_UPLEVEL, S_CA         ; CA_UpLevel
        mov     ax,GAMESIZE
        push    ax
        mov     ax,GAME6
        push    ax
        push    si
        farcall O_READ, 0
        add     sp,6
        cmp     ax,GAMESIZE
        jne     short lbad
        push    si
        call    dword ptr ds:[LOADHOOK] ; LoadGame
        add     sp,2
        or      ax,ax
        jz      short lbad
        mov     word ptr ds:[LOADEDGAME],1
        mov     word ptr ds:[GAME6+4],1
        jmp     short lclose
lbad:   mov     word ptr ds:[ABORTGAME],1
lclose: push    si
        farcall O_CLOSE, 0
        add     sp,2
        farcall O_DOWNLEVEL, S_CA       ; CA_DownLevel
ldone:  pop     si
        retf
qp_end:
        org     O_VWLIMIT
limit   label near
code ends
end
