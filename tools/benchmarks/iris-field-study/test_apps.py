"""Run each standalone CLI against real held-out data and malformed inputs."""
import argparse
import csv
from io import StringIO
import math
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from dataset import fixtures


def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('telemetry',type=Path); parser.add_argument('model_score',type=Path)
    args=parser.parse_args(); telemetry=args.telemetry.resolve(); model=args.model_score.resolve()
    with TemporaryDirectory() as tmp:
        directory=Path(tmp); file=directory/'data.csv'
        fixtures(directory)
        def run(binary,*args):
            return subprocess.run([binary,*args],capture_output=True,text=True,timeout=12)
        def good(binary,*args):
            child=run(binary,*args)
            assert child.returncode==0 and not child.stderr, (args,child.returncode,child.stderr)
            parsed=list(csv.DictReader(StringIO(child.stdout)))
            assert len(parsed)==1
            return parsed[0]
        def rejects(binary,text,args,message):
            file.write_bytes(text.encode())
            child=run(binary,file,*args)
            assert child.returncode==2 and not child.stdout and message in child.stderr, (text,args,child)
        row=good(telemetry,directory/'iris-readings.csv','sepal_length_cm','6')
        assert (row['observed'],row['missing'],row['at_or_above'],row['minimum'],row['maximum'])==('150','0','67','4.3','7.9')
        assert math.isclose(float(row['mean']),5.843333333333334,rel_tol=1e-14)
        row=good(model,directory/'iris-predictions.csv','actual','probability','0.5')
        assert [row[k] for k in ('examples','true_positive','true_negative','false_positive','false_negative')]==['30','10','19','1','0']
        with (directory/'iris-predictions.csv').open() as fp:
            expected=math.fsum((float(r['actual'])-float(r['probability']))**2 for r in csv.DictReader(fp))/30
        assert math.isclose(float(row['brier']),expected,rel_tol=1e-14) and row['recall']=='1'
        file.write_bytes(b'note,"value, mm"\r\n"X, Y","2.0"\r\n"He said ""hi""",\r\none,-1\r\n\r\n')
        row=good(telemetry,file,'value, mm','2')
        assert [row[k] for k in ('observed','missing','at_or_above','mean')]==['2','1','1','0.5']
        file.write_bytes(b'v\n1e308\n-1e308\n')
        assert float(good(telemetry,file,'v','0')['mean'])==0.0
        file.write_bytes(b'y,p\n1,0.5\n0,0.499\n')
        assert good(model,file,'y','p','0.5')['true_positive']=='1'
        file.write_bytes(b'y,p\n0,0.2\n0,0.3\n')
        row=good(model,file,'y','p','0.5')
        assert (row['precision'],row['recall'])==('','')
        for data,field,msg in [('x,y\n1,2,3\n','x','row width'),('x,x\n1,2\n','x','duplicate'),('x\nNaN\n','x','finite'),
                               ('x\n1e309\n','x','finite'),('x,y\n,\n','y','no numeric'),('x\n2\n','y','missing column'),
                               ('x,y\n"bad,2\n','y','unterminated'),('x,y\n"a"x,2\n','y','unexpected text')]:
            rejects(telemetry,data,[field,'0'],msg)
        for data,params,msg in [('y,p\n2,0.5\n',['y','p','0.5'],'label'),('y,p\n1,1.2\n',['y','p','0.5'],'probability'),
                                ('y,p\n1,0.5\n',['p','p','0.5'],'different'),('y,p\n',['y','p','0.5'],'no predictions'),
                                ('y,p\n1,0.5\n',['y','p','4'],'threshold')]:
            rejects(model,data,params,msg)
    print('Both field tools passed real input, quoted CSV, edge cases and invalid-data checks.')


if __name__=='__main__':
    main()
