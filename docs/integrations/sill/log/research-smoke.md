# Sill smoke tests (bash.exe = <sill-checkout>/target/release/bash.exe)

### $ <sill-checkout>/target/release/bash.exe --version
sill 0.6.4 (brush 0.4.0, git:1a55a15)
[exit=0]

### $ <sill-checkout>/target/release/bash.exe -c echo héllo; exit 7
héllo
[exit=7]

0000000   #   #   #       $       F   :   /   r   e   p   o   s   /   s
0000020   i   l   l   /   t   a   r   g   e   t   /   r   e   l   e   a
0000040   s   e   /   b   a   s   h   .   e   x   e       -   c       e
### $ <sill-checkout>/target/release/bash.exe -c printf "a\nb\nc\n" | grep b | wc -l
1
[exit=0]

### $ <sill-checkout>/target/release/bash.exe -c echo out > <tmp>/sm.txt; echo more >> <tmp>/sm.txt; cat <tmp>/sm.txt; ls nonexist 2>&1 >/dev/null; echo "rc=$?"
out
more
ls: cannot access 'nonexist': No such file or directory
rc=2
[exit=0]

### $ <sill-checkout>/target/release/bash.exe -c cd /c/Windows && pwd; cd <repos> && pwd
C:/Windows
<repos>
[exit=0]

### $ <sill-checkout>/target/release/bash.exe -c pwd
<oxide-repo>
[exit=0]

### $ <sill-checkout>/target/release/bash.exe -c echo $MYVAR; env | grep -c MYVAR
passthru
1
[exit=0]

### $ <sill-checkout>/target/release/bash.exe -lc echo login; shopt -q login_shell && echo is_login; echo $0
login
is_login
<sill-checkout>\target\release\bash.exe
[exit=0]

### $ <sill-checkout>/target/release/bash.exe -c -l echo dash-c-l; echo $BASH_VERSION; echo $BASH
dash-c-l
5.2.37(1)-release
<sill-checkout>/target/release/bash.exe
[exit=0]

### $ <sill-checkout>/target/release/bash.exe -c echo "q: \"a b\" 'c d'"; printf "[%s]\n" "a b" "c"
q: "a b" 'c d'
[a b]
[c]
[exit=0]

### $ <sill-checkout>/target/release/bash.exe -c echo out; echo err >&2; exit 3
out
err
[exit=3]

### $ <sill-checkout>/target/release/bash.exe -c printf "x\r\ny\n" | od -c | head -2
0000000   x  \r  \n   y  \n
0000005
[exit=0]

### stdin
from stdin
[exit=0]
### stdin script
script-via-stdin
[exit=4]
### background
bg-started
waited
[exit=0]
### timeout kill of parent

real	0m2.558s
user	0m0.046s
sys	0m0.061s
[exit=124]
### SILL_TRACE
t
{"pid":18896,"cwd":"<oxide-repo>","argv":["<sill-checkout>\\target\\release\\bash.exe","-lc","echo t"]}
### no PATH-translation test
### $ <sill-checkout>/target/release/bash.exe -c cygpath -w /c/Windows; echo $PWD; echo $HOME; echo $OSTYPE; type -p bash
C:\Windows
<oxide-repo>
%USERPROFILE%
msys
<sill-checkout>/target/release/bash.exe
[exit=0]


### UTF-8 bytes of 'echo héllo' (od; expect c3 a9)
 68 c3 a9 6c 6c 6f 0a
### orphan check: timeout-killed 'ping' child
[exit=124]
INFO: No tasks are running which match the specified criteria.
