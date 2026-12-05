// Optionaler Live-Test. Protokolliert ausschließlich Dienststatus, keine Anbieter-Schlüssel.
import {readFile,writeFile} from 'node:fs/promises';
import path from 'node:path';
import { createRunDirectory } from './test-output.cjs';
import places from '../place-data.js';
const output = createRunDirectory('live-services');
const source=await readFile(new URL('../app.js',import.meta.url),'utf8');
const query=places.bboxQuery(JSON.parse(await readFile(new URL('../data/districts.geojson',import.meta.url),'utf8')));
const endpoints=['https://overpass.private.coffee/api/interpreter'];
const report={date:new Date().toISOString(),overpass:[],tiles:null};
let overpassOK=false;
for(const endpoint of endpoints){
  try{
    const response=await fetch(endpoint,{method:'POST',headers:{'Content-Type':'application/x-www-form-urlencoded;charset=UTF-8','User-Agent':'StadtConnectMannheim/1.0 (manual service verification)'},body:'data='+encodeURIComponent(query),signal:AbortSignal.timeout(15000)});
    let data;try{data=await response.json()}catch{}
    const elements=Array.isArray(data?.elements)?data.elements.length:0;
    const item={host:new URL(endpoint).hostname,status:response.status,type:response.headers.get('content-type'),elements};report.overpass.push(item);console.log(item);
    if(response.ok&&elements>0){await writeFile(path.join(output,'live-osm.json'),JSON.stringify(data));overpassOK=true;break}
  }catch(e){const item={host:new URL(endpoint).hostname,error:e.name,detail:e.cause?.code||e.message};report.overpass.push(item);console.log(item)}
}
let tilesOK=false;
try{
  const browserKey=process.env.STADTCONNECT_CARTO_BROWSER_KEY;
  if(!browserKey)throw Error('STADTCONNECT_CARTO_BROWSER_KEY fehlt.');
  const template=source.match(/L\.tileLayer\('([^']+)'/)[1];
  const z=13,lat=49.458,lon=8.467,x=Math.floor((lon+180)/360*2**z),y=Math.floor((1-Math.asinh(Math.tan(lat*Math.PI/180))/Math.PI)/2*2**z);
  const tileUrl=new URL(template.replace('{z}',z).replace('{x}',x).replace('{y}',y));
  tileUrl.searchParams.set('key',browserKey);
  const response=await fetch(tileUrl,{signal:AbortSignal.timeout(15000)});
  report.tiles={host:new URL(template).hostname,status:response.status,type:response.headers.get('content-type'),bytes:(await response.arrayBuffer()).byteLength};console.log(report.tiles);
  tilesOK=response.ok&&/^image\/png(?:;|$)/i.test(report.tiles.type||'')&&report.tiles.bytes>0;
}catch(e){report.tiles={error:e.name,detail:e.cause?.code||e.message};console.log(report.tiles)}
report.passed=Number(overpassOK)+Number(tilesOK);
report.failed=2-report.passed;
await writeFile(path.join(output,'live-result.json'),JSON.stringify(report,null,2));
if(!overpassOK)console.error('Overpass: keine erfolgreiche Antwort mit OSM-Elementen.');
if(!tilesOK)console.error('CARTO: keine erfolgreiche Antwort mit einer PNG-Kachel.');
console.log(`Bestanden: ${report.passed}; fehlgeschlagen: ${report.failed}`);
if(report.failed)process.exitCode=1;
