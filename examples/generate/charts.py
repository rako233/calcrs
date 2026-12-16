#!/usr/bin/env python3
"""Generate `examples/charts.sheet.yaml`: an Overview sheet and one sheet per chart type,
each with its data from A3 and the chart at F3. Run: `python3 examples/generate/charts.py`.
"""

import pathlib
import random
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
random.seed(7)

def col(i):
    s=''
    i+=1
    while i:
        i,r=divmod(i-1,26); s=chr(65+r)+s
    return s

def q(v):
    v=str(v)
    if re.fullmatch(r"[A-Za-z][A-Za-z0-9 ]*", v) and v.lower() not in ('yes','no','true','false','on','off','null'):
        return v
    return "'" + v.replace("'", "''") + "'"

sheets=[]
def sheet(name, title, note, table, chart, styles=None, widths=None):
    """table: list of rows starting at A3; first row header."""
    cells={}
    cells['A1']=(title,'title')
    cells['A2']=(note,'note')
    for r,row in enumerate(table):
        for c,v in enumerate(row):
            if v is None: continue
            st='header' if r==0 else (styles or {}).get(c)
            cells[f"{col(c)}{r+3}"]=(v,st)
    sheets.append((name,cells,chart,widths or {}))

months=['Jan','Feb','Mar','Apr','May','Jun','Jul','Aug','Sep','Oct','Nov','Dec']

# Line
sales=[120,135,150,148,170,185,190,182,175,195,210,240]
costs=[90,95,100,104,110,118,121,119,116,124,130,145]
sheet('Line','Line chart','Monthly sales and costs; markers and gridlines on.',
  [['Month','Sales','Costs']]+[[m,s,c] for m,s,c in zip(months,sales,costs)],
  dict(type='line',data='A3:C15',header=True,labels=True,title='Sales and costs',
       y_title='k$',markers=True,grid='value'))
# Column
sheet('Column','Column chart','Quarterly revenue per region, side by side, with data labels.',
  [['Quarter','North','South','West'],['Q1',42,35,28],['Q2',48,37,31],['Q3',51,40,36],['Q4',60,44,39]],
  dict(type='column',data='A3:D7',header=True,labels=True,title='Revenue per region',
       data_labels=True,grid='value'))
# Bar
sheet('Bar','Bar chart','Units sold per product, horizontal bars with data labels.',
  [['Product','Units'],['Laptop',320],['Phone',540],['Tablet',210],['Monitor',180],['Keyboard',390],['Mouse',460]],
  dict(type='bar',data='A3:B9',header=True,labels=True,title='Units sold',legend=False,data_labels=True))
# Area
web=[30,32,35,40,42,47,50,52,55,60,66,75]; store=[60,58,57,55,56,54,52,51,50,49,50,55]; phone=[20,21,20,22,23,22,21,22,23,24,25,28]
sheet('Area','Area chart','Orders per sales channel, stacked.',
  [['Month','Web','Store','Phone']]+[[m,a,b,c] for m,a,b,c in zip(months,web,store,phone)],
  dict(type='area',data='A3:D15',header=True,labels=True,title='Orders per channel',stacking='stacked'))
# Scatter
pts=[]
for _ in range(20):
    h=round(random.uniform(155,195),1); w=round(0.9*h-90+random.gauss(0,5),1); pts.append([h,w])
pts.sort()
sheet('Scatter','Scatter chart','Height against weight with a linear trendline and its equation.',
  [['Height (cm)','Weight (kg)']]+pts,
  dict(type='scatter',data='A3:B23',header=True,labels=True,title='Height and weight',
       x_title='Height (cm)',y_title='Weight (kg)',trendline='linear',trend_equation=True))
# Bubble
bub=[[12,8,120],[25,3,300],[8,15,60],[18,-2,180],[30,5,420],[5,22,40],[15,10,150],[22,1,240]]
sheet('Bubble','Bubble chart','Market share (x), growth (y) and revenue (bubble size): series come as value + size pairs.',
  [['Share %','Growth %','Revenue']]+bub,
  dict(type='bubble',data='A3:C11',header=True,labels=True,title='Products',
       x_title='Market share %',y_title='Growth %',legend=False))
# Histogram
rt=[round(random.gauss(220,45)) for _ in range(40)]
sheet('Histogram','Histogram','Distribution of 40 response times in bins of 25 ms (empty bin width = automatic).',
  [['Response time (ms)']]+[[v] for v in rt],
  dict(type='histogram',data='A3:A43',header=True,title='Response times',x_title='ms',y_title='Count',legend=False,bin_width=25))
# Box
teams=[[round(random.gauss(m,s)) for _ in range(12)] for m,s in [(70,8),(76,5),(65,12)]]
teams[2][3]=110
sheet('Box','Box plot','Scores of three teams: quartiles, median, whiskers and an outlier.',
  [['Team A','Team B','Team C']]+[[teams[0][i],teams[1][i],teams[2][i]] for i in range(12)],
  dict(type='box',data='A3:C15',header=True,title='Scores',y_title='Points',data_labels=True))
# Waterfall
sheet('Waterfall','Waterfall chart','From revenue to net income; a category named "total" shows the running total.',
  [['Item','Amount'],['Revenue',1200],['Cost of goods',-450],['Salaries',-300],['Marketing',-120],
   ['Other income',80],['Taxes',-90],['Net total',None]],
  dict(type='waterfall',data='A3:B10',header=True,labels=True,title='Income statement',data_labels=True))
# Pie
sheet('Pie','Pie chart','Monthly expenses: slices clockwise from 12 o\'clock, shares inside.',
  [['Expense','Amount'],['Rent',1200],['Food',450],['Transport',180],['Utilities',150],['Leisure',220]],
  dict(type='pie',data='A3:B8',header=True,labels=True,title='Expenses'))
# Doughnut
sheet('Doughnut','Doughnut chart','Sales per channel in two years: one ring per series (2025 inside).',
  [['Channel','2025','2026'],['Web',40,52],['Store',35,30],['Phone',15,10],['Partners',10,8]],
  dict(type='doughnut',data='A3:C7',header=True,labels=True,title='Sales per channel'))
# Radar
sheet('Radar','Radar chart','Skills of two candidates on six axes.',
  [['Skill','Anna','Ben'],['Rust',8,5],['SQL',6,8],['Design',4,7],['Testing',7,6],['Writing',5,8],['Ops',6,4]],
  dict(type='radar',data='A3:C9',header=True,labels=True,title='Skills',markers=True))
# Combo
rev=[200,210,230,220,250,270,280,275,260,290,310,350]; cst=[150,152,165,160,170,180,186,184,178,190,200,220]
combo=[['Month','Revenue','Costs','Margin']]
for i,m in enumerate(months):
    combo.append([m,rev[i],cst[i],f"=(B{i+4}-C{i+4})/B{i+4}"])
sheet('Combo','Combo chart','Revenue and costs as columns, the margin (formulas) as a line on the right axis.',
  combo,
  dict(type='combo',data='A3:D15',header=True,labels=True,title='Revenue, costs and margin',
       y_title='k$',y2_title='Margin',grid='value'),
  styles={3:'percent'})

overview=[['Sheet','Chart type','Shows']]
for name,cells,chart,_ in sheets:
    overview.append([name,chart['type'],cells['A2'][0]])

out=[]
out.append('# calcrs example: one sheet per chart type. Open with `calcrs examples/charts.sheet.yaml`;')
out.append('# Generated by examples/generate/charts.py; edit that script, not this file.')
out.append('# switch sheets with Ctrl+PageDown. Charts need a terminal with the Kitty graphics protocol')
out.append('# (Kitty, Ghostty, WezTerm, ...); elsewhere a box with the title is shown.')
out.append('format_version: 1')
out.append('styles:')
out.append('  title: { bold: true, fg: blue }')
out.append('  note: { italic: true }')
out.append('  header: { bold: true, border: bottom }')
out.append('  percent: { number: percent, decimals: 1 }')
out.append('sheets:')
# Overview sheet
out.append('  - name: Overview')
out.append('    column_widths: { A: 12, B: 12, C: 90 }')
out.append('    cells:')
out.append("      A1: { value: 'Charts in calcrs', style: title }")
out.append("      A2: { value: 'One sheet per chart type (Ctrl+PageDown: next sheet). <leader> p s selects a chart, Enter opens its settings.', style: note }")
for r,row in enumerate(overview):
    for c,v in enumerate(row):
        st=', style: header' if r==0 else ''
        out.append(f"      {col(c)}{r+4}: {{ value: {q(v)}{st} }}")
for name,cells,chart,widths in sheets:
    out.append(f'  - name: {name}')
    out.append('    column_widths: { A: 18 }')
    out.append('    charts:')
    keys=['type','data']
    items=[f"type: {chart['type']}",f"data: {chart['data']}","anchor: F3","size: 64x20"]
    for k,v in chart.items():
        if k in ('type','data'): continue
        if isinstance(v,bool):
            items.append(f"{k}: {'true' if v else 'false'}")
        else:
            items.append(f"{k}: {q(v) if isinstance(v,str) else v}")
    out.append('      - { ' + ', '.join(items) + ' }')
    out.append('    cells:')
    def key(a):
        m=re.fullmatch(r"([A-Z]+)(\d+)",a); return (int(m.group(2)), m.group(1))
    for a in sorted(cells,key=key):
        v,st=cells[a]
        s=f", style: {st}" if st else ''
        out.append(f"      {a}: {{ value: {q(v)}{s} }}")
open(ROOT / 'examples' / 'charts.sheet.yaml','w').write('\n'.join(out)+'\n')
print(len(sheets),"chart sheets")
