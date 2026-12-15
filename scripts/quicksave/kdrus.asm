; Keen Dreams v1.93 and v1.13, segment ID_US_TEXT: QCond and QuickSave,
; in US_CenterSaveWindow and US_RestoreSaveWindow (never called).
include KDREAMS.INC
code segment byte public 'CODE'
assume cs:code, ds:code, ss:code

        org     O_QCOND
IFDEF ESCONLY
; far: called from CheckKeys in place of its Esc compare, whose jne follows.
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
; far: called from CheckKeys in place of its F1-F7/Esc test.
; ax = 1: go into the control panel block (F1-F5, F7, Esc, F9).
qcond:
        mov     al,byte ptr ds:[LASTSCAN]
        cmp     al,64                   ; F6: QuickSave, here
        je      short save
        cmp     al,59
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

; as USL_CtlDSButtonCustom for slot 7 (SAVEGM6), named QUICK, without questions
quicksave:
        push    si
        mov     word ptr ds:[GAME6+6],5551h     ; "QU"
        mov     word ptr ds:[GAME6+8],4349h     ; "IC"
        mov     word ptr ds:[GAME6+10],004Bh    ; "K", 0
        mov     ax,6
        push    ax
        push    cs
        call    near ptr givesavename
        add     sp,2
        mov     dx,33152                ; S_IREAD | S_IWRITE | S_IFREG
        push    dx
        mov     dx,33026                ; O_CREAT | O_BINARY | O_WRONLY
        push    dx
        push    ax
        farcall O_OPEN, 0
        add     sp,6
        cmp     ax,-1
        je      short sdone
        mov     si,ax
        mov     ax,GAMESIZE
        push    ax
        mov     ax,GAME6
        push    ax
        push    si
        farcall O_WRITE, 0
        add     sp,6
        cmp     ax,GAMESIZE
        jne     short sclose
        push    si
        call    dword ptr ds:[SAVEHOOK] ; SaveGame
        add     sp,2
        or      ax,ax
        jz      short sclose
        mov     word ptr ds:[GAME6+4],1 ; present
sclose: push    si
        farcall O_CLOSE, 0
        add     sp,2
sdone:  farcall O_CLEARKEYS, S_IN       ; IN_ClearKeysDown
        pop     si
        ret
qs_end:
        org     O_USLIMIT
limit   label near

        org     O_GIVESAVE
givesavename label near
code ends
end
