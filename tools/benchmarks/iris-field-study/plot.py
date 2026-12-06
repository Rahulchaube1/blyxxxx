"""Render the two timing intervals from an actual run. Requires Matplotlib."""
import json
from pathlib import Path
import statistics
import sys
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt


data=json.loads(Path(sys.argv[1]).read_text())
names=[('blyx','Blyx'),('rust','Rust'),('julia','Julia'),('numpy','NumPy')]
fig,axes=plt.subplots(1,2,figsize=(10,3.7),sharey=True,dpi=145,layout='constrained')
fig.patch.set_facecolor('#f8faf8')
for ax,(key,title) in zip(axes,[('kernel_ms','Inside the 20,000-pass loop'),('wall_ms','Launch through exit')]):
    ax.set_facecolor('#f8faf8')
    for index,(slug,label) in enumerate(names):
        values=data['results'][slug][key]
        y=len(names)-1-index
        ax.scatter(values,[y]*len(values),s=24,alpha=.35,color='#24756b',zorder=2)
        ax.scatter(statistics.median(values),y,marker='D',s=38,color='#072b32',zorder=3)
    ax.set_title(title,loc='left',fontsize=13,weight='bold',color='#123337',pad=12)
    ax.set_xscale('log'); ax.set_xlim(1,1600); ax.set_xticks([1,10,100,1000],['1','10','100','1,000'])
    ax.set_xlabel('Milliseconds · logarithmic scale',loc='left',fontsize=9)
    ax.grid(axis='x',color='#cfddd6',linewidth=.8); ax.tick_params(length=0,pad=7)
    ax.set_yticks(range(4),[label for _,label in reversed(names)])
    ax.set_ylim(-.7,3.7)
    for side in ax.spines.values(): side.set_visible(False)
fig.savefig(sys.argv[2],facecolor=fig.get_facecolor(),metadata={'Title':'UCI Iris reduction timings'})
