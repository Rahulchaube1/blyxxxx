"""Time the same 150-row Iris reduction with the published x86-64 Blyx compiler."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import random
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from dataset import HERE, SHA256, rows


def measured(args, cwd, env):
    start = time.perf_counter_ns()
    child = subprocess.run(args,cwd=cwd,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=120)
    duration = (time.perf_counter_ns()-start)/1e6
    if child.returncode:
        raise RuntimeError(f"{Path(args[0]).name} exited {child.returncode}: {child.stderr.decode()}")
    return child.stdout.decode(), duration


def executable(name):
    path=shutil.which(name)
    if path is None:
        raise SystemExit(f"Install {name} to run the complete study")
    return path


def main():
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--compiler',type=Path,required=True,help='Released Linux x86-64 blyxc-selfhost')
    cli.add_argument('--julia',default='julia')
    cli.add_argument('--runs',type=int,default=7)
    cli.add_argument('--passes',type=int,default=20000)
    cli.add_argument('--output',type=Path,required=True)
    args=cli.parse_args()
    if sys.platform!='linux' or platform.machine()!='x86_64' or args.runs<3 or args.passes<2 or args.passes%2:
        cli.error('Use Linux x86-64, at least three fresh processes and a positive even pass count.')
    compiler=str(args.compiler.resolve(strict=True))
    rustc=executable('rustc'); julia=executable(args.julia)
    cpu=min(os.sched_getaffinity(0)); os.sched_setaffinity(0,{cpu})
    env=dict(os.environ,OMP_NUM_THREADS='1',OPENBLAS_NUM_THREADS='1',MKL_NUM_THREADS='1',JULIA_NUM_THREADS='1',PYTHONDONTWRITEBYTECODE='1')
    julia_flags=[julia,'--startup-file=no','--threads=1']
    version=lambda cmd: subprocess.check_output(cmd,env=env,text=True).strip()
    dataset=rows()
    left=[float(r[0]) for r in dataset]; right=[float(r[2]) for r in dataset]
    def accurate(a,b):
        dot=math.fsum(x*y for x,y in zip(a,b))
        dist=math.fsum((x-y)**2 for x,y in zip(a,b))
        return math.fsum([dot,dist,dot/(math.hypot(*a)*math.hypot(*b)),math.fsum(a)])
    first=accurate(left,right)
    expected=args.passes*(first+accurate(right,left))/2
    filenames={'blyx':'kernel.blyx.in','rust':'kernel_rust.rs','numpy':'kernel_numpy.py','julia':'kernel_julia.jl'}
    records={name:{'build_ms':[],'startup_ms':[],'wall_ms':[],'kernel_ms':[],'peak_rss_kib':[],
                   'source_lines':sum(bool(line.strip()) for line in (HERE/file).read_text().splitlines())} for name,file in filenames.items()}
    with tempfile.TemporaryDirectory() as temp:
        root=Path(temp)
        for s in list(filenames.values())[1:]:
            shutil.copyfile(HERE/s,root/s)
        main=(HERE/'kernel.blyx.in').read_text().replace('LEFT_VALUES',','.join(map(str,left))).replace('RIGHT_VALUES',','.join(map(str,right))).replace('PASSES',str(args.passes))
        (root/'kernel.blyx').write_text(main)
        (root/'values.py').write_text(f'LEFT={left!r}\nRIGHT={right!r}\nPASSES={args.passes}\n')
        (root/'values.jl').write_text(f'const LEFT=Float64{left!r}\nconst RIGHT=Float64{right!r}\nconst PASSES={args.passes}\n')
        (root/'values.rs').write_text(f'const LEFT:[f64;{len(left)}]={left!r};\nconst RIGHT:[f64;{len(right)}]={right!r};\nconst PASSES:usize={args.passes};\n')
        (root/'hello.blyx').write_text('fn main() { println!(0); }\n')
        (root/'hello.rs').write_text('fn main() { println!("0"); }\n')
        local_compiler=shutil.copyfile(compiler,root/'blyxc-selfhost')
        local_compiler.chmod(0o755)
        builds={'blyx':[str(local_compiler),'build','kernel.blyx','-o','app-blyx'],'rust':[rustc,'-C','opt-level=3','-C','target-cpu=native','kernel_rust.rs','-o','app-rust']}
        for name,cmd in builds.items():
            measured(cmd,root,env)
            for i in range(3):
                (root/f'app-{name}').unlink(missing_ok=True)
                _,elapsed=measured(cmd,root,env)
                records[name]['build_ms'].append(elapsed)
            (root/f'app-{name}').chmod(0o755)
            records[name]['binary_bytes']=(root/f'app-{name}').stat().st_size
        for name,cmd in [('blyx',[compiler,'build','hello.blyx','-o','hello-blyx']),('rust',[rustc,'-C','opt-level=3','hello.rs','-o','hello-rust'])]:
            measured(cmd,root,env); (root/f'hello-{name}').chmod(0o755)
        commands={'blyx':[str(root/'app-blyx')],'rust':[str(root/'app-rust')],'numpy':[sys.executable,'-B','kernel_numpy.py'],'julia':[*julia_flags,'kernel_julia.jl']}
        startup={'blyx':[str(root/'hello-blyx')],'rust':[str(root/'hello-rust')],'numpy':[sys.executable,'-B','-c','import numpy; print(0)'],'julia':[*julia_flags,'-e','using LinearAlgebra; println(0)']}
        def validate(key,out):
            checksum,ns,observed_first=out.strip().splitlines()
            if not math.isclose(float(checksum),expected,rel_tol=2e-11) or not math.isclose(float(observed_first),first,rel_tol=2e-13) or int(ns)<=0:
                raise ValueError(f'{key} produced unexpected numerical output: {out}')
            return float(checksum),int(ns)
        def sample(key,keep):
            out,wall=measured(commands[key],root,env)
            checksum,ns=validate(key,out)
            hello,startup_wall=measured(startup[key],root,env)
            assert hello.strip()=='0'
            if keep:
                # A separate GNU time process reads this program's resource usage. This
                # avoids both timing the profiler and inheriting the larger Python launcher's RSS.
                output,_=measured(['/usr/bin/time','-f','%M','-o','rss.txt',*commands[key]],root,env)
                validate(key,output)
                rss=int((root/'rss.txt').read_text())
                row=records[key]
                row['kernel_ms'].append(ns/1e6); row['wall_ms'].append(wall)
                row['startup_ms'].append(startup_wall); row['peak_rss_kib'].append(rss)
                row['observed_checksum']=checksum
        for key in records:
            sample(key,False)
        schedule=list(records)*args.runs
        random.Random(53).shuffle(schedule)
        for key in schedule:
            sample(key,True)
    for row in records.values():
        row['median']={label:statistics.median(row[label]) for label in ['startup_ms','wall_ms','kernel_ms','peak_rss_kib','build_ms'] if row[label]}
    result={'dataset_doi':'10.24432/C56C76','dataset_sha256':SHA256,'rows':len(left),'passes':args.passes,'runs':args.runs,'expected_checksum':expected,'relative_tolerance':2e-11,
            'first_score':first,'compiler_sha256':hashlib.sha256(Path(compiler).read_bytes()).hexdigest(),'systems':platform.platform(),'affinity_cpu':cpu,'cpu':next(line.split(':',1)[1].strip() for line in Path('/proc/cpuinfo').read_text().splitlines() if line.startswith('model name')),
            'versions':{'blyx':version([compiler,'--version']),'rust':version([rustc,'--version']),'julia':version([julia,'--version']),'python':sys.version.split()[0],'numpy':version([sys.executable,'-c','import numpy; print(numpy.__version__)'])},'results':records}
    args.output.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    for key,row in records.items():
        print(key,row['median'],flush=True)


if __name__=='__main__':
    main()
