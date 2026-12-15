; QuickSave (F6) and QuickLoad (F9) for Keen 1-3 v1.31 and v1.32, and
; Keen 1 v1.34. Addresses are offsets in the load image (CS = 0) and in DGROUP.
; Assemble with /dEP=1, /dEP=2 or /dEP=3, and /dVER=132 or /dVER=134 for
; those versions (v1.31 without).
code segment byte public 'CODE'
assume cs:code, ds:code, ss:code

GS_SIZE     equ 92

IFNDEF VER
VER         equ 131
ENDIF

IF EP EQ 1 AND VER EQ 132
GAMESTATE   equ 0AB9Ah
CANSAVE     equ 0A71Ch
RESTORED    equ 0AB94h
EXTENSION   equ 2516h
CAMX        equ 0A808h
CAMY        equ 0A80Ch
KEENX       equ 0A800h
KEENY       equ 0A804h
WMAP_RET    equ 7BA7h
A_QS        equ     6583h          ; InputInt, unused
A_HOOK      equ 0CC3h          ; DoFkeys as in v1.31, 1Dh bytes on
A_DEFLT     equ 0D4Ah
A_TAIL      equ 0D4Ch
A_CLEARKEYS equ 5D0Eh
A_LOADFILE  equ 5D8Ch
A_SAVEFILE  equ 5E37h
A_VERIFY    equ 6455h
A_WORLDMAP  equ 7CE5h
A_SAVEMENU  equ 9B7Eh
A_PAUSE     equ 0C018h
A_STRCAT    equ 0D814h
ENDIF
IF EP EQ 1 AND VER EQ 134
GAMESTATE   equ 0A8FAh
CANSAVE     equ 0A47Ch
RESTORED    equ 0A8F4h
EXTENSION   equ 250Eh
CAMX        equ 0A568h
CAMY        equ 0A56Ch
KEENX       equ 0A560h
KEENY       equ 0A564h
WMAP_RET    equ 7B78h
A_QS        equ     6544h          ; InputInt, unused
A_HOOK      equ 0CC3h
A_DEFLT     equ 0D4Ah
A_TAIL      equ 0D4Ch
A_CLEARKEYS equ 5CCFh
A_LOADFILE  equ 5D4Dh
A_SAVEFILE  equ 5DF8h
A_VERIFY    equ 6416h
A_WORLDMAP  equ 7CB6h
A_SAVEMENU  equ 9ACDh
A_PAUSE     equ 0BCE6h
A_STRCAT    equ 0D9D1h
ENDIF
IF EP EQ 1 AND VER EQ 131
GAMESTATE   equ 0AA94h
CANSAVE     equ 0AAFCh
RESTORED    equ 0AA8Eh
EXTENSION   equ 2506h
CAMX        equ 0A702h
CAMY        equ 0A706h
KEENX       equ 0A6FAh
KEENY       equ 0A6FEh
WMAP_RET    equ 7AB4h          ; return address of main's call to WorldMap
A_QS        equ     6498h          ; InputInt, unused
A_HOOK      equ 0CA6h          ; DoFkeys: last compare, to the default case
A_DEFLT     equ 0D2Ah
A_TAIL      equ 0D2Ch
A_CLEARKEYS equ 5C3Ah
A_LOADFILE  equ 5CB8h
A_SAVEFILE  equ 5D63h
A_VERIFY    equ 636Bh
A_WORLDMAP  equ 7C04h
A_SAVEMENU  equ 9AB4h
A_PAUSE     equ 0BF44h
A_STRCAT    equ 0D71Ah
ENDIF
IF EP EQ 2 AND VER EQ 132
GAMESTATE   equ 996Ah
CANSAVE     equ 94ECh
RESTORED    equ 9964h
EXTENSION   equ 246Ch
CAMX        equ 95D8h
CAMY        equ 95DCh
KEENX       equ 95D0h
KEENY       equ 95D4h
WMAP_RET    equ 7F65h
A_QS        equ     2AE2h          ; InputInt, unused
A_HOOK      equ 0CF0h          ; DoFkeys: the jump to the default case after the table search; the key is in [bp-6]
A_DEFLT     equ 0D77h
A_TAIL      equ 0D7Bh
A_CLEARKEYS equ 227Fh
A_LOADFILE  equ 22FDh
A_SAVEFILE  equ 23AAh
A_VERIFY    equ 29BCh
A_WORLDMAP  equ 80A1h
A_SAVEMENU  equ 9499h
A_PAUSE     equ 0B338h
A_STRCAT    equ 0D048h
ENDIF
IF EP EQ 3 AND VER EQ 132
GAMESTATE   equ 9BE4h
CANSAVE     equ 974Ch
RESTORED    equ 9BDAh
EXTENSION   equ 2568h
CAMX        equ 984Ch
CAMY        equ 9850h
KEENX       equ 9838h
KEENY       equ 983Ch
WMAP_RET    equ 8847h
A_QS        equ     2A30h          ; InputInt, unused
A_HOOK      equ 0CF0h          ; as in Keen 2 v1.32
A_DEFLT     equ 0D77h
A_TAIL      equ 0D7Bh
A_CLEARKEYS equ 21CDh
A_LOADFILE  equ 224Bh
A_SAVEFILE  equ 22F8h
A_VERIFY    equ 290Ah
A_WORLDMAP  equ 8983h
A_SAVEMENU  equ 0A28Dh
A_PAUSE     equ 0C5B0h
A_STRCAT    equ 0E29Bh
ENDIF
IF EP EQ 2 AND VER EQ 131
GAMESTATE   equ 9AAAh
CANSAVE     equ 9B12h
RESTORED    equ 9AA4h
EXTENSION   equ 2466h
CAMX        equ 9718h
CAMY        equ 971Ch
KEENX       equ 9710h
KEENY       equ 9714h
WMAP_RET    equ 7EC4h
A_QS        equ     2A6Bh          ; InputInt, unused
A_HOOK      equ 0CA6h
A_DEFLT     equ 0D2Ah
A_TAIL      equ 0D2Ch
A_CLEARKEYS equ 220Dh
A_LOADFILE  equ 228Bh
A_SAVEFILE  equ 2336h
A_VERIFY    equ 293Eh
A_WORLDMAP  equ 8014h
A_SAVEMENU  equ 9491h
A_PAUSE     equ 0B65Ch
A_STRCAT    equ 0CE55h
ENDIF
IF EP EQ 3 AND VER EQ 131
GAMESTATE   equ 9D14h
CANSAVE     equ 9E22h
RESTORED    equ 9D0Ah
EXTENSION   equ 2562h
CAMX        equ 997Ch
CAMY        equ 9980h
KEENX       equ 9968h
KEENY       equ 996Ch
WMAP_RET    equ 87CDh
A_QS        equ     29FFh          ; InputInt, unused
A_HOOK      equ 0CF7h          ; DoFkeys: the jump to the default case after the table search; the key is in DI
A_DEFLT     equ 0D7Eh
A_TAIL      equ 0D82h
A_CLEARKEYS equ 21BAh
A_LOADFILE  equ 2238h
A_SAVEFILE  equ 22E5h
A_VERIFY    equ 28DAh
A_WORLDMAP  equ 891Bh
A_SAVEMENU  equ 0A2ADh
A_PAUSE     equ 0C9BAh
A_STRCAT    equ 0E190h
ENDIF

mkname macro
        sub     sp,16
        mov     bx,sp
        mov     word ptr [bx],4153h     ; "SA"
        mov     word ptr [bx+2],4556h   ; "VE"
        mov     word ptr [bx+4],3944h   ; "D9"
        mov     word ptr [bx+6],002Eh   ; ".", 0
        push    word ptr ds:[EXTENSION]
        push    bx
        call    near ptr strcat
        add     sp,4
        mov     bx,sp
endm

        org     A_QS
qs:
IF EP EQ 3 AND VER EQ 131
        mov     ax,di
ENDIF
IF EP GT 1 AND VER EQ 132
        mov     ax,word ptr [bp-6]
ENDIF
        cmp     ax,64                   ; F6
        je      short save
        cmp     ax,67                   ; F9
        jne     short nokey
        jmp     near ptr load
nokey:
        jmp     near ptr deflt

save:
        call    near ptr PauseSound
        cmp     word ptr ds:[CANSAVE],0
        jne     short dosave
        call    near ptr SaveMenu       ; "You can SAVE the game ONLY on the World Map!"
        inc     si
        jmp     near ptr tail
dosave:
        ; as SaveMenu does: the camera and Keen's position on the map
        mov     ax,word ptr ds:[CAMX+2]
        mov     dx,word ptr ds:[CAMX]
        mov     word ptr ds:[GAMESTATE+66],dx
        mov     word ptr ds:[GAMESTATE+68],ax
        mov     ax,word ptr ds:[CAMY+2]
        mov     dx,word ptr ds:[CAMY]
        mov     word ptr ds:[GAMESTATE+70],dx
        mov     word ptr ds:[GAMESTATE+72],ax
        mov     ax,word ptr ds:[KEENX+2]
        mov     dx,word ptr ds:[KEENX]
        mov     word ptr ds:[GAMESTATE+58],dx
        mov     word ptr ds:[GAMESTATE+60],ax
        mov     ax,word ptr ds:[KEENY+2]
        mov     dx,word ptr ds:[KEENY]
        mov     word ptr ds:[GAMESTATE+62],dx
        mov     word ptr ds:[GAMESTATE+64],ax
        mkname
        xor     ax,ax
        mov     dx,GS_SIZE
        push    ax
        push    dx
        mov     ax,GAMESTATE
        push    ds
        push    ax
        push    bx
        call    near ptr SaveFile
        add     sp,10+16
        inc     si
        jmp     near ptr tail

load:
        cmp     word ptr ds:[CANSAVE],0
        jne     short onmap
        jmp     near ptr deflt
onmap:
        ; find WorldMap's frame: the one that returns into main
        mov     bx,bp
walk:
        cmp     word ptr ss:[bx+2],WMAP_RET
        je      short found
        mov     bx,word ptr ss:[bx]
        or      bx,bx
        jnz     walk
        jmp     near ptr deflt
found:
        push    bx
        call    near ptr PauseSound
        mkname
        push    bx
        call    near ptr Verify
        add     sp,2
        or      dx,dx
        jne     short none
        cmp     ax,GS_SIZE
        jne     short none
        mov     bx,sp
        push    ds
        mov     ax,GAMESTATE
        push    ax
        push    bx
        call    near ptr LoadFile
        add     sp,6+16
        mov     word ptr ds:[RESTORED],1
        call    near ptr ClearKeys
        pop     bx
        mov     sp,bx                   ; drop every frame up to WorldMap's
        pop     bp
        jmp     near ptr WorldMap       ; and start it again, as after loading from the menu
none:
        add     sp,16+2
        inc     si
        jmp     near ptr tail
qs_end:

        org     A_HOOK
        jmp     near ptr qs

        org     A_DEFLT
deflt   label near                      ; default: return false
        org     A_TAIL
tail    label near                      ; i++ done: restore timecount, refresh, return true
        org     A_CLEARKEYS
ClearKeys label near
        org     A_LOADFILE
LoadFile label near
        org     A_SAVEFILE
SaveFile label near
        org     A_VERIFY
Verify  label near
        org     A_WORLDMAP
WorldMap label near
        org     A_SAVEMENU
SaveMenu label near
        org     A_PAUSE
PauseSound label near
        org     A_STRCAT
strcat  label near
code ends
end
