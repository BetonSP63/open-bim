import sys, html.parser, json, re
class P(html.parser.HTMLParser):
    def __init__(s):
        super().__init__(); s.tables=[]; s.stack=[]; s.cell=None; s.row=None
    def handle_starttag(s,t,a):
        a=dict(a)
        if t=='table': s.stack.append([]); 
        elif t=='tr' and s.stack: s.row=[]
        elif t in('td','th') and s.row is not None:
            s.cell={'t':'','cs':int(a.get('colspan','1') or 1),'rs':int(a.get('rowspan','1') or 1)}
        elif t in ('br','p') and s.cell is not None: s.cell['t']+=' '
        elif t=='sup' and s.cell is not None: s.cell['t']+='^'
    def handle_endtag(s,t):
        if t in('td','th') and s.cell is not None and s.row is not None:
            s.cell['t']=re.sub(r'\s+',' ',s.cell['t']).strip(); s.row.append(s.cell); s.cell=None
        elif t=='tr' and s.row is not None and s.stack:
            s.stack[-1].append(s.row); s.row=None
        elif t=='table' and s.stack:
            s.tables.append(s.stack.pop())
    def handle_data(s,d):
        if s.cell is not None: s.cell['t']+=d
def grid(rows, use_cs=True):
    # expand rowspan/colspan
    out=[]; pending={}
    for r in rows:
        line=[]; ci=0; it=iter(r)
        cells=list(r); k=0
        while k<len(cells) or ci in pending:
            if ci in pending:
                txt,left=pending[ci]; line.append(txt)
                if left>1: pending[ci]=(txt,left-1)
                else: del pending[ci]
                ci+=1; continue
            c=cells[k]; k+=1
            for j in range(c['cs'] if use_cs else 1):
                line.append(c['t'])
                if c['rs']>1: pending[ci]=(c['t'],c['rs']-1)
                ci+=1
        out.append(line)
    return out
def load(path, use_cs=True):
    p=P(); p.feed(open(path,encoding='utf-8',errors='replace').read())
    return [grid(t,use_cs) for t in p.tables]
if __name__=='__main__':
    ts=load(sys.argv[1])
    for i,t in enumerate(ts):
        if len(t)<3: continue
        print('### table',i,len(t),'rows')
        for r in t[:int(sys.argv[2]) if len(sys.argv)>2 else 6]: print(' | '.join(r))
