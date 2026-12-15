; Keen 4-6 v1.4 EGA, segment ID_US_1_TEXT: QCond and QuickSave,
; in US_CenterSaveWindow and US_RestoreSaveWindow (never called); for Keen 4
; v1.4 EGA segment ID_VW_TEXT, in VW_DrawSprite (never called either).
include KEEN456.INC
code segment byte public 'CODE'
assume cs:code, ds:code, ss:code

        org     O_QCOND
IFDEF ESCONLY
; far: called from CheckKeys in place of its Esc compare, whose je follows.
; Zero flag: go into the control panel block (Esc, F9).
qcond:
        mov     al,byte ptr ds:[LASTSCAN]
        cmp     al,64                   ; F6: QuickSave, here
        je      short save
        cmp     al,67                   ; F9: QuickLoad, through the block
        je      short qcdone
        cmp     al,1
qcdone: retf
save:   call    quicksave
        or      sp,sp                   ; clears the zero flag
        retf
ELSE
; far: called from CheckKeys in place of its F2-F7/Esc test.
; ax = 1: go into the control panel block (F2-F5, F7, Esc, F9).
qcond:
        mov     al,byte ptr ds:[LASTSCAN]
        cmp     al,64                   ; F6: QuickSave, here
        je      short save
        cmp     al,60
        jb      short c1
        cmp     al,65
        jbe     short yes
c1:     cmp     al,1
        je      short yes
        cmp     al,67                   ; F9: QuickLoad, through the block
        jne     short no
yes:    mov     ax,1
        retf
save:   call    quicksave
no:     xor     ax,ax
        retf
ENDIF

; as USL_DoSaveGame for slot 6 (SAVEGAM5), named QUICK, without questions
quicksave:
        push    si
        mov     word ptr ds:[GAME5+8],5551h     ; "QU"
        mov     word ptr ds:[GAME5+10],4349h    ; "IC"
        mov     word ptr ds:[GAME5+12],004Bh    ; "K", 0
        mov     word ptr ds:[GAME5+4],PRINTX    ; oldtest
        mov     ax,5
        push    ax
IF S_QCOND EQ S_US1
        push    cs
        call    near ptr givesavename
ELSE
        farcall O_GIVESAVE, S_US1       ; USL_GiveSaveName
ENDIF
        add     sp,2
        mov     dx,33152                ; S_IREAD | S_IWRITE | S_IFREG
        push    dx
        mov     dx,33026                ; O_CREAT | O_BINARY | O_WRONLY
        push    dx
        push    ax
        farcall O_OPEN, 0               ; open
        add     sp,6
        cmp     ax,-1
        je      short sdone
        mov     si,ax
        mov     ax,GAMESIZE
        push    ax
        mov     ax,GAME5
        push    ax
        push    si
        farcall O_WRITE, 0              ; write
        add     sp,6
        cmp     ax,GAMESIZE
        jne     short sclose
        push    si
        call    dword ptr ds:[SAVEHOOK] ; SaveTheGame
        add     sp,2
        or      ax,ax
        jz      short sclose
        mov     word ptr ds:[GAME5+6],1 ; present
sclose: push    si
        farcall O_CLOSE, 0              ; close
        add     sp,2
sdone:  farcall O_CLEARKEYS, S_IN        ; IN_ClearKeysDown
        pop     si
        ret
qs_end:
        org     O_US1LIMIT
limit   label near

IF S_QCOND EQ S_US1
        org     O_GIVESAVE
givesavename label near
ENDIF
code ends
end
