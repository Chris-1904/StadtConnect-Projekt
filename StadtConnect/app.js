'use strict';
/* StadtConnect Mannheim – Frontend für den geschlossenen Testbetrieb. */
const LOCAL_DATA=globalThis.STADT_DATA||{boundaries:{features:[]},subdistricts:{features:[]},boundaryVersion:'missing'};
const CATEGORIES=StadtPlaces.categories;
const ALL_DISTRICTS='Alle drei Stadtbezirke';
const DISTRICTS=[ALL_DISTRICTS,'Lindenhof','Neckarau','Rheinau'];
const SPORT_CATEGORIES=['Basketballplätze','BMX-Anlagen','Calisthenics-Anlagen','Fußballplätze / Bolzplätze','Laufbahnen','Skateparks','Tischtennisplatten'];
const MEETUP_CATEGORIES=['Bibliotheken',...SPORT_CATEGORIES];
const PATHS={
  map:'<polygon points="3 6 9 3 15 6 21 3 21 18 15 21 9 18 3 21 3 6"/><path d="M9 3v15M15 6v15"/>',
  list:'<path d="M8 6h13M8 12h13M8 18h13"/><path d="M3 6h.01M3 12h.01M3 18h.01"/>',
  plus:'<path d="M12 5v14M5 12h14"/>',search:'<circle cx="11" cy="11" r="7"/><path d="m20 20-4-4"/>',
  location:'<path d="M20 10c0 5-8 11-8 11S4 15 4 10a8 8 0 1 1 16 0Z"/><circle cx="12" cy="10" r="2.5"/>',
  calendar:'<rect x="3" y="5" width="18" height="16" rx="2"/><path d="M7 3v4M17 3v4M3 10h18"/>',
  users:'<circle cx="9" cy="8" r="3"/><path d="M3 20v-2a6 6 0 0 1 12 0v2M17 8a3 3 0 0 1 0 6M18 15a5 5 0 0 1 3 5"/>',
  user:'<circle cx="12" cy="8" r="4"/><path d="M4 21v-2a8 8 0 0 1 16 0v2"/>',
  message:'<path d="M21 11.5a8.5 8.5 0 0 1-8.5 8.5 9 9 0 0 1-4-.9L3 21l1.8-5.4A8.5 8.5 0 1 1 21 11.5Z"/>',
  arrow:'<path d="M5 12h14m-6-6 6 6-6 6"/>',back:'<path d="M19 12H5m6 6-6-6 6-6"/>',
  refresh:'<path d="M20 7v5h-5M4 17v-5h5"/><path d="M5 9a8 8 0 0 1 14-2l1 2M19 15a8 8 0 0 1-14 2l-1-2"/>',
  x:'<path d="M18 6 6 18M6 6l12 12"/>', check:'<path d="m5 12 5 5L20 7"/>',
  alert:'<path d="m12 3 10 18H2L12 3Z"/><path d="M12 9v5m0 3h.01"/>', clock:'<circle cx="12" cy="12" r="9"/><path d="M12 7v5l4 2"/>',
  edit:'<path d="m4 20 4-.8L20 7a2 2 0 0 0-3-3L5 16 4 20Z"/>',
  filter:'<path d="M3 5h18L14 13v6l-4 2v-8L3 5Z"/>',
  book:'<path d="M12 6a9 9 0 0 0-9-2v15a9 9 0 0 1 9 2V6ZM12 6a9 9 0 0 1 9-2v15a9 9 0 0 0-9 2V6Z"/>',
  basketball:'<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 4 3 14 0 18M12 3c-3 4-3 14 0 18M5 5c5 4 9 10 14 14"/>',
  volleyball:'<circle cx="12" cy="12" r="9"/><path d="M12 3c4 2 5 6 4 9m-4-9c-3 3-3 7-3 10m-6-1c5-2 9-1 12 3m5-8c-4 2-8 5-9 13m-5-2c4-3 9-5 15-5"/>',
  bike:'<circle cx="5.5" cy="17" r="3.5"/><circle cx="18.5" cy="17" r="3.5"/><path d="m5.5 17 5-10 4 10H5.5m5-10h5l3 10M9 7H7"/>',
  strength:'<path d="M3 10v4m4-7v10m10-10v10m4-7v4M7 12h10M1 8v8m22-8v8"/>',
  football:'<circle cx="12" cy="12" r="9"/><path d="m12 8 4 3-1.5 5h-5L8 11l4-3Zm-4 3-4-1m12 1 4-1m-10.5 6-1 4m6-4 1 4"/>',
  run:'<circle cx="15.5" cy="4.5" r="2"/><path d="m12 9 3 3 4 1M12 9l-4 4-4 1m8-5-1 6-5 5m5-5 5 2 2 4"/>',
  parkour:'<circle cx="15" cy="4" r="2"/><path d="M5 20h6v-4h6v-4h4M12 8l4 3 4-1M12 8 8 14l4 2"/>',
  skate:'<path d="m3 13 15 2a3 3 0 0 0 3-3v-1M3 13c0 4 5 5 8 5h9"/><circle cx="7" cy="20" r="1"/><circle cx="17" cy="20" r="1"/>',
  paddle:'<rect x="5" y="3" width="10" height="14" rx="5"/><path d="M10 17v5M15 8l6 0"/>',
  eye:'<path d="M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12Z"/><circle cx="12" cy="12" r="3"/>',
  logout:'<path d="M9 4H5a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h4M14 16l4-4-4-4m4 4H9"/>',
  report:'<path d="M5 21V4m0 0c4-3 10 3 15 0v11c-5 3-11-3-15 0"/>',
  save:'<path d="M4 3h14l3 3v15H3V3h1Zm2 0v7h11V3M7 21v-8h10v8"/>',
  info:'<circle cx="12" cy="12" r="9"/><path d="M12 11v6m0-10h.01"/>'
};
const CATEGORY_ICONS={'Basketballplätze':'basketball','Beachvolleyballplätze':'volleyball','Bibliotheken':'book','BMX-Anlagen':'bike','Calisthenics-Anlagen':'strength','Fußballplätze / Bolzplätze':'football','Laufbahnen':'run','Outdoor-Fitnessanlagen':'strength','Parkour-Anlagen':'parkour','Skateparks':'skate','Tischtennisplatten':'paddle','Volleyballplätze':'volleyball'};
const icon=(name,extra='')=>`<svg class="svg-icon ${extra}" viewBox="0 0 24 24" aria-hidden="true" focusable="false">${PATHS[name]||PATHS.info}</svg>`;
const catIcon=(category)=>icon(CATEGORY_ICONS[category]||'location');
const escapeHtml=(s)=>String(s??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const attr=(s)=>escapeHtml(s);
function storageGet(key){try{return localStorage.getItem(key)}catch{return null}}
function storageSet(key,value){try{localStorage.setItem(key,value)}catch{}}
let ui={page:'Entdecken',detail:null,modal:null,modalData:null,selectedPlace:null,placeQuery:'',district:ALL_DISTRICTS,selectedCats:new Set(),activityQuery:'',actDistrict:ALL_DISTRICTS,actCategory:'Alle',actDate:'',actSpots:false,actQuick:'',mobileMode:'map'};
const FILTER_KEY='stadtconnect_activity_filters_v1';
function saveActivityFilters(){storageSet(FILTER_KEY,JSON.stringify({query:ui.activityQuery,district:ui.actDistrict,category:ui.actCategory,date:ui.actDate,spots:ui.actSpots,quick:ui.actQuick}))}
function clearActivityFilters(){try{localStorage.removeItem(FILTER_KEY)}catch{}}
function restoreActivityFilters(){let saved;try{saved=JSON.parse(storageGet(FILTER_KEY)||'null')}catch{saved=null}if(!saved||typeof saved!=='object')return;
  if(typeof saved.query==='string')ui.activityQuery=saved.query.slice(0,100);
  if(DISTRICTS.includes(saved.district))ui.actDistrict=saved.district;
  if(saved.category==='Alle'||MEETUP_CATEGORIES.includes(saved.category))ui.actCategory=saved.category;
  if(typeof saved.date==='string'&&/^\d{4}-\d\d-\d\d$/.test(saved.date)&&saved.date>=berlinTime.day())ui.actDate=saved.date;
  ui.actSpots=saved.spots===true;
  if(['today','week'].includes(saved.quick)&&!ui.actDate)ui.actQuick=saved.quick}
const MAP_FILTER_KEY='stadtconnect_map_filters_v1';
function saveMapFilters(){storageSet(MAP_FILTER_KEY,JSON.stringify({query:ui.placeQuery,district:ui.district,categories:[...ui.selectedCats],boundaries:ui.showBoundaries!==false}))}
function restoreMapFilters(){let saved;try{saved=JSON.parse(storageGet(MAP_FILTER_KEY)||'null')}catch{saved=null}if(!saved||typeof saved!=='object')return;
  if(typeof saved.query==='string')ui.placeQuery=saved.query.slice(0,100);
  if(DISTRICTS.includes(saved.district))ui.district=saved.district;
  if(Array.isArray(saved.categories))ui.selectedCats=new Set(saved.categories.filter(c=>CATEGORIES.includes(c)));
  if(saved.boundaries===false)ui.showBoundaries=false}
restoreActivityFilters();restoreMapFilters();
let realPlaces=[], placesLoading=true, placesError='';
let leafletMap=null,markerLayer=null,boundaryLayer=null,tileErrorCount=0,markerIndex=new Map(),mapResizeObserver=null;
const placeById=id=>realPlaces.find(p=>p.id===id||p.alternateIds?.includes(id));
function announce(message){let e=document.getElementById('announcer');if(e)e.textContent=message;const old=document.querySelector('.toast');old?.remove();let toast=document.createElement('div');toast.className='toast';toast.textContent=message;document.body.appendChild(toast);setTimeout(()=>toast.remove(),3500)}
const anyMatch=(s,q)=>String(s||'').toLocaleLowerCase('de').includes(q.trim().toLocaleLowerCase('de'));
const isSafeUrl=(url)=>{try{let parsed=new URL(url);return ['https:','http:'].includes(parsed.protocol)?parsed.href:null}catch{return null}};
const linkTo=(url,label)=>{let safe=isSafeUrl(url);return safe?`<a href="${attr(safe)}" target="_blank" rel="noopener noreferrer">${escapeHtml(label)}</a>`:''};
async function loadPlaces(){
  placesLoading=true;
  placesError='';
  updatePlaceFilters(false);
  try {
    realPlaces=await api.places();
  } catch(error) {
    realPlaces=[];
    placesError=apiMessage(error);
  } finally {
    placesLoading=false;
    if(ui.page==='Entdecken'&&ui.detail) render();
    else updatePlaceFilters(false);
  }
}
function filteredPlaces(){let q=ui.placeQuery;if(LOCAL_DATA.boundaries.features.length!==3)return [];return realPlaces.filter(p=>
  (ui.district===ALL_DISTRICTS||p.district===ui.district)&&(!ui.selectedCats.size||p.categories.some(c=>ui.selectedCats.has(c)))&&
  anyMatch(`${p.name} ${p.categories.join(' ')} ${p.address} ${p.district}`,q));
}
function mountMap(){
  let el=document.getElementById('leafletMap');if(!el)return;
  if(LOCAL_DATA.boundaries.features.length!==3){const failure=document.getElementById('mapFailure');failure.textContent='Amtliche Bezirksgrenzen fehlen. Es werden keine ungeprüften Orte oder Marker angezeigt.';failure.classList.remove('hidden');return}
  if(!window.L){document.getElementById('mapFailure').textContent='Die Kartenbibliothek Leaflet konnte nicht geladen werden. Internetverbindung prüfen.';document.getElementById('mapFailure').classList.remove('hidden');return}
  if(leafletMap&&leafletMap.getContainer()===el){leafletMap.invalidateSize();return}
  if(leafletMap){mapResizeObserver?.disconnect();leafletMap.remove();leafletMap=null}
  const animate=!window.matchMedia('(prefers-reduced-motion:reduce)').matches;
  leafletMap=L.map(el,{scrollWheelZoom:false,zoomControl:true,zoomAnimation:animate,fadeAnimation:animate,markerZoomAnimation:animate});
  const mountedMap=leafletMap;
  boundaryLayer=L.geoJSON(LOCAL_DATA.boundaries,{interactive:false,style:{color:'#087f83',weight:1.5,opacity:.65,fillOpacity:.025,dashArray:'5 5'},attribution:'Grenzen: &copy; <a href="https://geoportal-mannheim.de/nutzungsbedingungen/" target="_blank" rel="noopener noreferrer">Stadt Mannheim (2026)</a> / dl-de/by-2-0, bearbeitet'});
  if(ui.showBoundaries!==false)boundaryLayer.addTo(leafletMap);
  fitDistrict();
  if(ui.mapView)leafletMap.setView(ui.mapView.center,ui.mapView.zoom);
  leafletMap.on('moveend',()=>{if(leafletMap!==mountedMap)return;ui.mapView={center:mountedMap.getCenter(),zoom:mountedMap.getZoom()};highlightMapMarker()});
  let previousSize=[el.clientWidth,el.clientHeight];
  mapResizeObserver=new ResizeObserver(()=>{if(leafletMap!==mountedMap||!el.isConnected||!el.clientWidth||!el.clientHeight)return;const changed=previousSize[0]!==el.clientWidth||previousSize[1]!==el.clientHeight;previousSize=[el.clientWidth,el.clientHeight];mountedMap.invalidateSize({pan:false});if(changed&&!ui.selectedPlace)fitDistrict()});mapResizeObserver.observe(el);
  tileErrorCount=0;
  // Bestehende funktionsfähige CARTO-Voyager-Key-Konfiguration aus dem Ausgangsprojekt.
  const browserKey=globalThis.STADTCONNECT_CARTO_BROWSER_KEY;
  const tileQuery=browserKey?'?key='+encodeURIComponent(browserKey):'';
  const tileLayer=L.tileLayer('https://basemaps.cartocdn.com/rastertiles/voyager/{z}/{x}/{y}.png'+tileQuery,{
    subdomains:'abcd',maxZoom:19,attribution:'&copy; <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noopener noreferrer">OpenStreetMap-Mitwirkende</a> &copy; <a href="https://carto.com/attributions" target="_blank" rel="noopener noreferrer">CARTO</a>'
  });
  tileLayer.on('tileerror',()=>{tileErrorCount++;if(tileErrorCount>=4){let issue=document.getElementById('mapFailure');if(issue){issue.textContent='Kartenbilder konnten nicht vollständig geladen werden. Kartenanbieter oder Netzwerk prüfen.';issue.classList.remove('hidden')}}});
  tileLayer.addTo(leafletMap);
  markerLayer=typeof L.markerClusterGroup==='function'?L.markerClusterGroup({showCoverageOnHover:false,maxClusterRadius:42,spiderfyOnMaxZoom:true,animate}):L.layerGroup();
  markerLayer.addTo(leafletMap);
  updateMapMarkers(false);
  setTimeout(()=>leafletMap?.invalidateSize(),90);
}
function updateMapMarkers(fit=true){
  if(!leafletMap||!markerLayer)return;
  markerLayer.clearLayers();markerIndex.clear();let pts=filteredPlaces();
  for(const p of pts){let c=p.categories[0];const markerIcon=L.divIcon({className:'',html:`<div class="osm-pin ${ui.selectedPlace===p.id?'selected':''}">${catIcon(c)}</div>`,iconSize:[34,34],iconAnchor:[17,17]});
    const marker=L.marker([p.lat,p.lon],{icon:markerIcon,title:p.name,alt:p.name});
    const popup=`<div><strong>${escapeHtml(p.name)}</strong><p>${escapeHtml(p.district)} · ${escapeHtml(p.categories.join(', '))}</p><button class="btn sm" type="button" data-action="details-place" data-id="${attr(p.id)}">Ortsdetails ansehen</button></div>`;
    marker.bindPopup(popup);marker.on('click',()=>{ui.selectedPlace=p.id;highlightPlaceList(true);highlightMapMarker()});markerLayer.addLayer(marker);markerIndex.set(p.id,marker);
  }
  if(fit)fitDistrict();
}
function fitDistrict(){if(!leafletMap)return;const features=LOCAL_DATA.boundaries.features.filter(f=>ui.district===ALL_DISTRICTS||f.properties.name===ui.district);const bounds=L.geoJSON({type:'FeatureCollection',features}).getBounds();if(bounds.isValid())leafletMap.fitBounds(bounds,{padding:[16,16],maxZoom:14,animate:false})}
function highlightPlaceList(scroll=false){for(const el of document.querySelectorAll('[data-place-card]')){const selected=el.dataset.placeCard===ui.selectedPlace;el.classList.toggle('selected',selected);el.setAttribute('aria-current',String(selected));if(selected&&scroll){const list=el.closest('.place-list');if(list)list.scrollTop=el.offsetTop-list.offsetTop}}}
function highlightMapMarker(){for(const [id,m] of markerIndex){m.getElement()?.querySelector('.osm-pin')?.classList.toggle('selected',id===ui.selectedPlace)}}
function focusPlaceOnMap(id){const p=placeById(id);if(!p?.real)return;if(window.matchMedia('(max-width:780px)').matches){performAction('mobile-mode',{mode:'map'});document.getElementById('mapArea')?.scrollIntoView({block:'start'})}ui.selectedPlace=id;highlightPlaceList();highlightMapMarker();let marker=markerIndex.get(id);
  if(marker&&leafletMap){let go=()=>{leafletMap.setView([p.lat,p.lon],Math.max(15,leafletMap.getZoom()),{animate:false});highlightMapMarker();marker.openPopup()};
    if(typeof markerLayer.zoomToShowLayer==='function')markerLayer.zoomToShowLayer(marker,go);else go();
  }
}
function updatePlacesStatus(){
  const status=document.getElementById('placesStatus');
  if(status){
    status.textContent=placesLoading?'Orte werden geladen …':placesError||`${realPlaces.length} reale Orte`;
    status.setAttribute('aria-busy',String(placesLoading));
    document.querySelectorAll('[data-action="reload-places"]').forEach(button=>button.disabled=placesLoading);
  }
}
function btn(action,label,cls='btn',data={}){return `<button type="button" class="${cls}" data-action="${attr(action)}" ${Object.entries(data).map(([k,v])=>`data-${attr(k)}="${attr(v)}"`).join(' ')}>${label}</button>`}
function pill(text,cls=''){return `<span class="pill ${cls}">${text}</span>`}
function options(items,current){return items.map(it=>`<option value="${attr(it)}" ${it===current?'selected':''}>${escapeHtml(it)}</option>`).join('')}
function badgeCategory(cat){return pill(`${catIcon(cat)} ${escapeHtml(cat)}`,'gray')}
function header(){const navItems=[['Entdecken','map'],['Aktivitäten','calendar'],['Gruppen','users'],['Chats','message'],['Mein Profil','user']];return `<div class="demo-banner"><span class="demo-dot" aria-hidden="true"></span><strong>StadtConnect Mannheim</strong><span class="demo-separator">·</span> Geschlossener Testbetrieb · Für Studierende ab 18</div>
  <header class="top"><div class="shell top-inner"><button class="brand" type="button" data-action="navigate" data-page="Entdecken" aria-label="StadtConnect Mannheim – zu Entdecken"><span class="brand-mark">${icon('location','big')}</span><span>stadt<span class="brand-highlight">connect</span><span class="brand-city"> <small>Mannheim</small></span></span></button>
  <nav class="nav" aria-label="Hauptnavigation">${navItems.map(([page,symbol])=>`<button type="button" data-action="navigate" data-page="${page}" class="${ui.page===page?'active':''}" ${ui.page===page?'aria-current="page"':''}>${icon(symbol)}<span>${page}</span></button>`).join('')}</nav>
  <div class="top-actions">${btn('new-activity',`${icon('plus')}<span>Aktivität erstellen</span>`,'btn orange primary-cta')}</div></div></header>`}
function pageHeading(title,sub){
  const settings={
    'Entdecken':['map','Mannheim entdecken',`${realPlaces.length} Orte`, '3 Stadtbezirke · 12 Kategorien'],
    'Aktivitäten':['calendar','Sport & Lernen','Kommende Treffen','Nächster Termin zuerst'],
    'Gruppen':['users','Campus-Community','Gruppen','In Vorbereitung'],
    'Chats':['message','Dein Austausch','Chats','In Vorbereitung'],
    'Mein Profil':['user','Dein StadtConnect',api.account()?.displayName||'Gast','Studierende ab 18']
  };
  const [symbol,label,count,note]=settings[ui.page]||settings.Entdecken;
  return `<section class="page-heading"><div class="page-heading-copy"><div class="eyebrow">${icon(symbol)} ${escapeHtml(label)}</div><h1>${escapeHtml(title)}</h1><p>${escapeHtml(sub)}</p></div><div class="page-summary"><strong>${escapeHtml(count)}</strong><span>${escapeHtml(note)}</span></div></section>`;
}
function mapView(){return `<section class="maparea ${ui.mobileMode==='list'?'mobile-off':''}" aria-label="Karte"><div class="card map-card"><div class="sectionrow"><h2>${icon('map','big')} Karte entdecken</h2>${pill('OpenStreetMap','gray')}</div>
  <div class="map-wrap"><div id="leafletMap" role="region" aria-label="Interaktive Karte für Lindenhof, Neckarau und Rheinau"></div><div id="mapFailure" class="map-failure hidden" role="alert"></div></div>
  <div class="map-status"><span id="placesStatus" class="small muted" role="status" aria-live="polite"></span>${btn('reload-places',`${icon('refresh')} Orte neu laden`,'btn secondary sm')}</div>
  <label class="check-row small map-boundaries"><input type="checkbox" data-filter="district-outlines" ${ui.showBoundaries!==false?'checked':''}> Amtliche Bezirksgrenzen anzeigen</label><p class="small muted">Quellen: Stadt Mannheim, ergänzend OSM. ${!LOCAL_DATA.osmLiveConfirmed?'Aktueller OSM-Abruf nicht bestätigt. ':''}OSM-Karteneinträge sind nicht automatisch frei zugänglich. Angaben zur Nutzbarkeit bitte vor Ort prüfen. Zuordnung anhand amtlicher Bezirksgrenzen. Zugänglichkeit nicht bestätigt, sofern nicht anders angegeben.</p></div></section>`}
function displayPlaceLabels(o){return (o.categories||[]).map(c=>badgeCategory(c)).join('')}
function placeCard(o){return `<article class="place-row ${ui.selectedPlace===o.id?'selected':''}" data-place-card="${attr(o.id)}" tabindex="0" aria-label="${attr(o.name)} auf der Karte zeigen">
  <div class="head"><div class="place-title"><span class="place-icon">${catIcon(o.categories[0])}</span><span class="place-name">${escapeHtml(o.name)}</span></div>${pill(escapeHtml(o.district),'district-pill')}</div>
  <div class="meta">${displayPlaceLabels(o)}</div>
  <p class="small muted">${escapeHtml(o.sourceLabel||'Quellort')}${o.subdistrict?' · Stadtteil '+escapeHtml(o.subdistrict):''}</p><p class="place-access">${icon('info')} ${o.accessConfirmed?'Zugang laut Quelle bestätigt':'Zugänglichkeit nicht bestätigt'}</p>${o.address?`<p class="place-address">${icon('location')} ${escapeHtml(o.address)}</p>`:''}
  <div class="place-actions">${btn('focus-place',`${icon('map')} Auf Karte zeigen`,'btn secondary sm',{id:o.id})}${btn('details-place',`Details ${icon('arrow')}`,'btn ghost sm',{id:o.id})}</div></article>`}
function discoverResults(){const found=filteredPlaces();return `<section class="listarea ${ui.mobileMode==='map'?'mobile-off':''}" aria-label="Ergebnisliste"><div class="sectionrow"><h2>Gefundene Orte</h2><span class="counter" role="status">${found.length} ${found.length===1?'Ergebnis':'Ergebnisse'}</span></div>
  <div class="place-list" id="placesList" tabindex="0" aria-label="Gefundene Orte, scrollbar" aria-busy="${placesLoading}">${found.length?found.map(placeCard).join(''):`<div class="empty"><div class="empty-symbol">${icon(placesLoading?'refresh':'search')}</div><h3>${placesLoading?'Orte werden geladen …':placesError?'Ortsdaten nicht erreichbar':'Keine passenden Orte gefunden'}</h3><p>${placesLoading?'Die Karte und die Ortsdaten werden unabhängig geladen.':placesError&&!realPlaces.length?escapeHtml(placesError):'Probiere einen anderen Stadtbezirk oder setze die Filter zurück.'}</p>${placesError&&!realPlaces.length?btn('reload-places','Erneut versuchen','btn secondary sm'):btn('reset-place-filters','Filter zurücksetzen','btn secondary sm')}</div>`}</div></section>`;
}
function discoverPreview(){
  return `<section class="preview-section"><div class="sectionrow section-heading"><h2>Nächste Aktivitäten</h2>${btn('navigate',`Alle Aktivitäten ${icon('arrow')}`,'btn secondary sm',{page:'Aktivitäten'})}</div><div class="activity-grid">${preview.loading?' <p role="status">Aktivitäten werden geladen …</p>':preview.error?retryNotice(preview.error,'retry-view'):preview.items.map(activityCard).join('')||'<div class="empty">Keine kommenden Aktivitäten in diesem Stadtbezirk.</div>'}</div></section>`;
}
function discover(){if(ui.detail)return placeDetail(ui.detail);
  const filtersOpen=ui.filtersOpen??!window.matchMedia('(max-width:780px)').matches;
  return pageHeading('Dein nächster Treffpunkt.','Sportflächen und Lernorte in Lindenhof, Neckarau und Rheinau.')+
  `<details class="discover-filter-panel" id="discoverFilters" ${filtersOpen?'open':''}><summary>${icon('filter')} Suche & Filter <span>${ui.selectedCats.size?' · '+ui.selectedCats.size+' Kategorien':''}</span></summary><div class="filter-content"><div class="filters discover-search-panel"><label class="field">Ort suchen<input id="placeSearch" data-filter="place-query" type="search" placeholder="Name, Sportart oder Bibliothek" value="${attr(ui.placeQuery)}" autocomplete="off"></label>
  <label class="field">Stadtbezirk<select data-filter="place-district">${options(DISTRICTS,ui.district)}</select></label></div>
  <div class="filter-toolbar discover-filters-header"><strong>Ortskategorien <span class="small muted">Mehrfachauswahl möglich</span></strong>${btn('reset-place-filters',`${icon('refresh')} Filter zurücksetzen`,'btn ghost sm')}</div>
  <div class="category-grid" id="categoryGrid" role="group" aria-label="Ortskategorien filtern">${CATEGORIES.map(c=>`<button type="button" class="category-chip" data-action="toggle-category" data-category="${attr(c)}" aria-pressed="${ui.selectedCats.has(c)}">${catIcon(c)} ${escapeHtml(c)}</button>`).join('')}</div></div></details>
  <div class="mobile-toggle" aria-label="Karte oder Liste">${btn('mobile-mode',`${icon('map')} Karte`,ui.mobileMode==='map'?'btn':'btn secondary',{mode:'map'})}${btn('mobile-mode',`${icon('list')} Liste`,ui.mobileMode==='list'?'btn':'btn secondary',{mode:'list'})}</div>
  <div class="discover-grid"><div id="mapArea">${mapView()}</div><div id="discoverResults">${discoverResults()}</div></div>${discoverPreview()}`;
}
function updatePlaceFilters(fit=true){saveMapFilters();if(ui.page!=='Entdecken'||ui.detail)return;
  if(ui.selectedPlace&&!filteredPlaces().some(p=>p.id===ui.selectedPlace))ui.selectedPlace=null;
  let target=document.getElementById('discoverResults');if(target)target.innerHTML=discoverResults();
  for(const item of document.querySelectorAll('.category-chip'))item.setAttribute('aria-pressed',String(ui.selectedCats.has(item.dataset.category)));
  updateMapMarkers(fit);updatePlacesStatus();const count=document.querySelector('.page-summary strong');if(count)count.textContent=`${realPlaces.length} Orte`;let section=document.querySelector('.preview-section');if(section)section.outerHTML=discoverPreview();
}
function back(page){return btn('navigate',`${icon('back')} Zurück zu ${page}`,'btn ghost back-link',{page})}
function placeFact(id,title,symbol,content){return `<section class="place-fact" aria-labelledby="${id}"><span class="place-fact-icon">${icon(symbol)}</span><div><h2 id="${id}">${escapeHtml(title)}</h2>${content}</div></section>`}
function placeHours(info){
  if(info.status==='conflict')return '<p>Angaben ungeklärt</p><p class="fact-note">Die Quellen nennen unterschiedliche Zeiten.</p>';
  if(info.status!=='confirmed')return '<p>Nicht bekannt</p>';
  const source=info.source,stand=new Date(source.checkedAt).toLocaleDateString('de-DE');
  return `<dl class="place-hours">${info.entries.map(row=>`<div><dt>${escapeHtml(row.days)}</dt><dd>${escapeHtml(row.times)}</dd></div>`).join('')}</dl><p class="fact-note">${source.kind==='official'?'Laut Einrichtung':'Laut OpenStreetMap'} · Stand ${escapeHtml(stand)}</p>${info.holidayNote?`<p class="fact-note">${escapeHtml(info.holidayNote)}</p>`:''}`;
}
function placeDetail(id){const p=placeById(id);if(!p&&placesLoading)return '<p role="status">Orte werden geladen …</p>';if(!p&&placesError)return retryNotice(placesError,'reload-places');if(!p)return `<div class="empty">Dieser Ort ist nicht mehr verfügbar. ${btn('navigate','Zurück zur Karte','btn secondary',{page:'Entdecken'})}</div>`;
  const info=StadtInfo.view(p),library=info.library,location=info.location,categories=library?['Bibliotheken']:p.categories;
  const locationText=location.map(line=>`<p>${escapeHtml(line)}</p>`).join('')+(p.address?`<p class="fact-note">${escapeHtml(p.subdistrict||p.district)} · Stadtbezirk ${escapeHtml(p.district)}</p>`:(p.subdistrict&&p.subdistrict!==p.district?`<p class="fact-note">Stadtbezirk ${escapeHtml(p.district)}</p>`:''));
  const equipment=info.amenities.length?`<ul class="place-amenities">${info.amenities.map(item=>`<li>${escapeHtml(item)}</li>`).join('')}</ul>`:'';
  const usefulInfo=library?(equipment||'<p>Lernplätze nicht bestätigt</p>'):`<p>${escapeHtml(info.sports.join(', '))}</p>${equipment}`;
  return `<div class="detail place-detail">${back('Entdecken')}<div class="card"><div class="detail-head"><div><div class="eyebrow">${library?'Bibliothek':'Sportfläche'} · ${escapeHtml(p.district)}</div><h1>${catIcon(categories[0])} ${escapeHtml(p.name)}</h1><div class="card-chips">${categories.map(c=>pill(escapeHtml(StadtInfo.SPORTS[c]||c),'gray')).join('')}${pill(escapeHtml(p.subdistrict||p.district))}</div></div>${pill('Realer Ort','gray')}</div>
  <div class="place-facts">${placeFact('place-location','Standort','location',locationText+btn('show-place-map',`${icon('map')} Auf Karte anzeigen`,'btn ghost sm place-map-link',{id:p.id}))}
  ${placeFact('place-hours','Öffnungszeiten','clock',placeHours(info.openingHours))}
  ${placeFact('place-access','Zugang','users',`<p>${escapeHtml(info.access.label)}</p>${info.access.detail?`<p class="fact-note">${escapeHtml(info.access.detail)}</p>`:''}`)}
  ${placeFact('place-equipment',library?'Lernplätze & Ausstattung':'Sportarten / Ausstattung',library?'book':'basketball',usefulInfo)}
  </div>
  ${library&&p.website?`<p class="place-website">${linkTo(p.website,'Website der Bibliothek')} ${icon('arrow')}</p>`:''}
  <div class="place-detail-actions">${btn('new-activity',`${icon('plus')} Hier ${library?'Lerntreffen':'Sporttreffen'} erstellen`,'btn orange place-primary-action',{place:p.id})}${btn('copy-link',`${icon('arrow')} Link kopieren`,'btn ghost place-copy-link',{kind:'place'})}</div>
  <section class="place-activities" aria-labelledby="place-activities-heading"><h2 id="place-activities-heading">Geplante Aktivitäten an diesem Ort</h2><p class="small muted">Diese Zuordnung folgt in einer späteren Ausbaustufe.</p></section></div></div>`;
}
function dataCredits(){return `<details class="data-credits"><summary>Quellen & Lizenzen</summary><p>Orts- und Grenzdaten: © Stadt Mannheim (2026), <a href="https://www.govdata.de/dl-de/by-2-0" target="_blank" rel="noopener noreferrer">Datenlizenz Deutschland – Namensnennung 2.0</a>, bearbeitet.</p><p>Bereitsteller: <a href="https://www.mannheim.de" target="_blank" rel="noopener noreferrer">Stadt Mannheim</a> · <a href="https://www.gis-mannheim.de/mannheim/mod_ogc/index.php" target="_blank" rel="noopener noreferrer">Mannheimer Geodatendienste</a> · <a href="https://www.mannheim.de/de/bildung-staerken/stadtbibliothek/adressen-und-oeffnungszeiten" target="_blank" rel="noopener noreferrer">Stadtbibliothek Mannheim</a>.</p><p>Karten und ergänzende Ortsdaten: <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noopener noreferrer">© OpenStreetMap-Mitwirkende, ODbL</a> · <a href="https://carto.com/attributions" target="_blank" rel="noopener noreferrer">CARTO</a>. Die Öffnungszeiten stammen aus der jeweils angegebenen Einrichtung oder OpenStreetMap. <a href="./data/QUELLEN.md" target="_blank" rel="noopener noreferrer">Ausführliche Quellenangaben</a></p></details>`}
const whenShort=o=>berlinTime.format(o.startsAt,{weekday:'short',day:'2-digit',month:'short',hour:'2-digit',minute:'2-digit'});
const whenLong=o=>whenShort(o)+(o.endsAt?' – '+whenShort({startsAt:o.endsAt}):'')+' (Berlin)';
const occupied=o=>o.maxParticipants-o.availablePlaces;
const occupancy=o=>o.availablePlaces===0?'Ausgebucht':`${o.availablePlaces} ${o.availablePlaces===1?'Platz':'Plätze'} frei`;
function activityCard(o){
  const learning=o.kind==='study';
  const date=berlinTime.format(o.startsAt,{day:'numeric',month:'short'}).split(' ');
  return `<article class="activity-card ${learning?'is-learning':'is-sport'}"><div class="activity-art"><div class="activity-art-pattern" aria-hidden="true"></div><span class="activity-art-icon" aria-hidden="true">${catIcon(o.category)}</span><span class="activity-kind">${icon(learning?'book':'basketball')} ${learning?'Lerntreffen':'Sporttreffen'}</span><span class="activity-date"><strong>${escapeHtml(date[0].replace('.',''))}</strong><span>${escapeHtml(date[1])}</span></span></div>
  <div class="activity-inner"><div class="sectionrow activity-status-row">${badgeCategory(o.category)}${pill(escapeHtml(occupancy(o)),o.availablePlaces?'gray':'red')}</div>
  <h3>${escapeHtml(o.title)}</h3><div class="card-meta activity-major-meta"><span data-when>${icon('clock')} ${escapeHtml(whenShort(o))}</span><span>${icon('location')} ${escapeHtml(o.place.district)}</span></div>
  <p class="small muted activity-place">${icon('map')} ${escapeHtml(o.place.name)}</p><div class="card-meta activity-minor-meta"><span>${icon('users')} ${occupied(o)}/${escapeHtml(o.maxParticipants)} Teilnehmende</span></div>
  <div class="foot">${btn('details-activity',`Details ${icon('arrow')}`,'btn secondary sm',{id:o.id})}</div></div></article>`;
}
function activityFiltersUI(){return `<div class="card activity-filter-card"><div class="quick-filters" role="group" aria-label="Schnellfilter Zeitraum">${[['today','Heute'],['week','Diese Woche']].map(([mode,label])=>`<button type="button" class="btn sm ${ui.actQuick===mode?'':'secondary'}" data-action="activity-quick" data-mode="${mode}" aria-pressed="${ui.actQuick===mode}">${icon('calendar')} ${label}</button>`).join('')}</div><div class="filters filters-activities">
  <label class="field">Aktivität suchen<input id="activitySearch" data-filter="activity-query" value="${attr(ui.activityQuery)}" placeholder="Titel, Sportart oder Ort" maxlength="100" type="search"></label>
  <label class="field">Stadtbezirk<select data-filter="activity-district">${options(DISTRICTS,ui.actDistrict)}</select></label>
  <label class="field">Kategorie<select data-filter="activity-category">${options(['Alle',...MEETUP_CATEGORIES],ui.actCategory)}</select></label>
  ${dateField('activityDate','Datum',ui.actDate,false,'data-filter="activity-date"')}</div>
  <div class="filter-toolbar"><label class="check-row"><input type="checkbox" data-filter="activity-spots" ${ui.actSpots?'checked':''}> Nur freie Plätze</label>
  <span class="small muted">Meine Treffen und Teilnahmen folgen in einer späteren Ausbaustufe.</span>
  ${btn('reset-activity-filters','Filter zurücksetzen','btn ghost sm')}</div></div>`}
const list={items:[], cursor:null, loading:false, error:'', controller:null};
const preview={items:[], loading:true, error:'', controller:null};
const detail={item:null, own:null, loading:false, error:'', ownError:'', controller:null};
let authLoading=true, authError='', participationPending=false, logoutPending=false;

function retryNotice(message, action){
  return `<div class="empty" role="alert"><p>${escapeHtml(message)}</p>${btn(action,'Erneut versuchen','btn secondary sm')}</div>`;
}
function activityResults(){
  const today=berlinTime.day();
  const weekEnd=berlinTime.addDays(today,6);
  const items=list.items.filter(o=>(!ui.actSpots||o.availablePlaces>0)&&
    (ui.actQuick!=='week'||berlinTime.day(Date.parse(o.startsAt))<=weekEnd)&&
    anyMatch(`${o.title} ${o.category} ${o.place.name}`,ui.activityQuery));
  return `<div class="sectionrow section-heading activity-results-heading"><h2>Kommende Aktivitäten</h2><span class="small muted" role="status">${items.length} angezeigt · Nächster Termin zuerst</span></div>
  <div class="cards-two activity-results-grid" aria-busy="${list.loading}">${items.map(activityCard).join('')}
  ${list.loading?'<p role="status">Aktivitäten werden geladen …</p>':list.error?retryNotice(list.error,'retry-list'):
  items.length?'':`<div class="empty">${list.cursor?'Keine passenden Aktivitäten auf den geladenen Seiten.':ui.actQuick==='today'?'Heute gibt es keine passenden Aktivitäten.':'Keine passenden Aktivitäten.'}</div>`}</div>
  ${list.cursor&&!list.loading&&!list.error?btn('more-activities','Weitere Aktivitäten laden','btn secondary'):''}
  ${list.cursor&&(ui.actSpots||ui.activityQuery||ui.actQuick==='week')?'<p class="small muted">Die Zusatzfilter gelten für die geladenen Aktivitäten.</p>':''}`;
}
function paintActivityResults(){
  const box=document.getElementById('activityResults');
  if(box)box.innerHTML=activityResults();
}
function activities(){
  return ui.detail?activityDetail():pageHeading('Gemeinsam wird mehr draus.','Finde deine nächste Basketballrunde oder ein gemeinsames Lerntreffen.')+
    activityFiltersUI()+`<div id="activityResults">${activityResults()}</div>`;
}
function activityDetail(){
  const o=detail.item;
  const own=detail.own?.status;
  let controls='';
  if(authLoading)controls='<p role="status">Sitzung wird geprüft …</p>';
  else if(authError)controls=retryNotice(authError,'retry-session');
  else if(!api.account())controls=btn('login','Zur Teilnahme anmelden','btn orange');
  else if(detail.ownError)controls=retryNotice(detail.ownError,'retry-view');
  else if(!own)controls='<p role="status">Teilnahmestatus wird geladen …</p>';
  else if(own==='host')controls='<p>Du organisierst dieses Treffen.</p>';
  else if(participationPending)controls='<p role="status">Teilnahme wird aktualisiert …</p>';
  else if(Date.parse(o?.startsAt)>Date.now()){
    controls=own==='confirmed'?btn('withdraw','Teilnahme zurückziehen','btn secondary'):
      o?.availablePlaces?btn('join','Teilnehmen','btn orange'):'';
  }
  return `<div class="detail">${back('Aktivitäten')}${!o?
    detail.loading?'<p role="status">Aktivität wird geladen …</p>':retryNotice(detail.error,'retry-view'):
    `<div class="card"><div class="detail-head"><div><div class="card-chips">${badgeCategory(o.category)}</div><h1>${escapeHtml(o.title)}</h1><p>${escapeHtml(o.description)}</p></div>${pill(escapeHtml(occupancy(o)),o.availablePlaces?'gray':'red')}</div>
    <div class="detail-rows"><div><div class="section-caption">Termin & Ort</div><p data-when>${icon('calendar')} ${escapeHtml(whenLong(o))}</p><p>${icon('location')} ${escapeHtml(o.place.name)} · ${escapeHtml(o.place.district)}</p><p class="small muted">Treffpunkt: ${escapeHtml(o.meetingPoint)}</p></div>
    <div><div class="section-caption">Teilnahme</div><p>${icon('users')} ${occupied(o)}/${escapeHtml(o.maxParticipants)} Teilnehmende</p><p>${icon('user')} Host: ${escapeHtml(o.host.displayName)}</p>
    ${own==='confirmed'?'<p>Deine Teilnahme ist bestätigt.</p>':''}</div></div>
    ${o.topic?`<p>Lernthema: ${escapeHtml(o.topic)}</p>`:`<p>Niveau: ${escapeHtml(LEVELS[o.level])}</p>`}
    <div class="action-row activity-detail-actions">${controls}</div></div>`}</div>`;
}
function laterFeature(name){
  return pageHeading(name,`${name} stehen in einer späteren Ausbaustufe zur Verfügung.`);
}
function profile(){
  const account=api.account();
  return pageHeading('Mein Profil',account?'Dein Konto im geschlossenen Testbetrieb.':'Melde dich an, um Aktivitäten zu erstellen oder teilzunehmen.')+
    `<div class="detail"><div class="card">${authLoading?'<p role="status">Sitzung wird geprüft …</p>':authError?retryNotice(authError,'retry-session'):
    account?`<h2>${escapeHtml(account.displayName)}</h2>${logoutPending?'<p role="status">Abmeldung läuft …</p>':btn('logout','Abmelden','btn secondary')}<p class="small muted">Profilbearbeitung und E-Mail-Bestätigung folgen in einer späteren Ausbaustufe.</p>`:
    `<div class="action-row">${btn('login','Anmelden','btn orange')}${btn('register','Registrieren','btn secondary')}</div>`}</div></div>`;
}
function render(){
  if(leafletMap){mapResizeObserver?.disconnect();leafletMap.remove();leafletMap=null;markerLayer=null;markerIndex.clear()}
  let content=ui.page==='Entdecken'?discover():ui.page==='Aktivitäten'?activities():ui.page==='Gruppen'?laterFeature('Gruppen'):ui.page==='Chats'?laterFeature('Chats'):profile();
  document.getElementById('app').innerHTML=header()+`<main class="shell page-${ui.page==='Entdecken'?'discover':ui.page==='Aktivitäten'?'activities':ui.page==='Gruppen'?'groups':ui.page==='Chats'?'chats':'profile'}" id="main" tabindex="-1">${content}
  <footer class="footer">StadtConnect Mannheim · Studienprojekt · Stadt Mannheim · Leaflet / OpenStreetMap / CARTO · Keine Reservierung · <span id="productVersion">Version ${escapeHtml(document.querySelector('meta[name=stadtconnect-version]')?.content)}</span>${dataCredits()}</footer></main>`;
  if(ui.page==='Entdecken'&&!ui.detail){mountMap();updatePlacesStatus()}
}
const PAGE_SLUGS={'Entdecken':'entdecken','Aktivitäten':'aktivitaeten','Gruppen':'gruppen','Chats':'chats','Mein Profil':'profil'};
function hashFor(page,detail){return `#/${PAGE_SLUGS[page]||'entdecken'}${detail?'/'+encodeURIComponent(detail):''}`}
function routeFromHash(hash=location.hash){const m=/^#\/([a-z]+)(?:\/(.+))?$/.exec(hash||'');if(!m)return null;
  const page=Object.keys(PAGE_SLUGS).find(k=>PAGE_SLUGS[k]===m[1]);if(!page)return null;
  let detail=null;if(m[2]&&['Entdecken','Aktivitäten','Gruppen'].includes(page)){try{detail=decodeURIComponent(m[2])}catch{detail=null}}
  return {page,detail}}
function syncHash(){const h=hashFor(ui.page,ui.detail);if(location.hash!==h){try{history.pushState(null,'',h)}catch{}}}
async function copyCurrentLink(){
  try{await navigator.clipboard.writeText(location.href);announce('Link kopiert.')}
  catch{announce('Link konnte nicht kopiert werden. Du kannst ihn aus der Adressleiste kopieren.')}
}
function navigate(page,detail=null,fromHistory=false){ui.page=page;ui.detail=detail;closeModal(false);if(!fromHistory)syncHash();refreshView();window.scrollTo({top:0,behavior:'instant'});document.getElementById('main')?.focus({preventScroll:true})}
function field(name,label,value='',extra='',span=''){return `<label class="field ${span}" data-field="${name}">${escapeHtml(label)}${extra.startsWith('textarea')?`<textarea name="${attr(name)}" ${extra.replace(/^textarea/,'')} >${escapeHtml(value)}</textarea>`:`<input name="${attr(name)}" value="${attr(value)}" ${extra}>`}<span class="error hidden" data-error="${name}" role="alert"></span></label>`}
function dateField(name,label,iso='',required=false,extra=''){
  return `<div class="field date-field" data-field="${name}">
    <label for="date-${name}">${escapeHtml(label)}</label>
    <input id="date-${name}" name="${name}" type="text" placeholder="TT.MM.JJJJ"
      value="${attr(dateInput.format(iso))}" autocomplete="off" ${required?'aria-required="true"':''} ${extra}>
    <span class="error hidden" id="error-${name}" data-error="${name}" role="alert"></span>
    <details class="date-calendar">
      <summary>Kalender <span class="sr-only">für ${escapeHtml(label.replace(/ \*$/, ''))}</span></summary>
      <div class="calendar-header">
        <button type="button" data-month-step="-1" aria-label="Vorheriger Monat">‹</button>
        <span data-month-label aria-live="polite"></span>
        <button type="button" data-month-step="1" aria-label="Nächster Monat">›</button>
      </div>
      <div class="calendar-days"></div>
    </details>
  </div>`;
}
function timeField(name,label,required=false){
  return field(name,label,'',`type="text" placeholder="HH:mm" autocomplete="off" ${required?'aria-required="true"':''}`);
}
function readLocalDate(input){
  if(!input.value&&!input.hasAttribute('aria-required'))return '';
  return dateInput.parse(input.value);
}
function normalizeDateTime(form,data){
  let valid=true;
  for(const input of form.querySelectorAll('.date-field input, input[placeholder="HH:mm"]')){
    const isDate=input.closest('.date-field');
    const value=isDate?readLocalDate(input):
      !input.value&&!input.hasAttribute('aria-required')?'':/^(?:[01]\d|2[0-3]):[0-5]\d$/.test(input.value)?input.value:null;
    if(value===null){
      fieldError(form,input.name,isDate?'Bitte gib ein gültiges Datum im Format TT.MM.JJJJ ein.':'Bitte gib eine gültige Uhrzeit im Format HH:mm ein (00:00 bis 23:59).');
      if(valid)input.focus();
      valid=false;
    }else data[input.name]=value;
  }
  return valid;
}
function selectField(name,label,items,current='',span=''){return `<label class="field ${span}" data-field="${name}">${escapeHtml(label)}<select name="${attr(name)}">${options(items,current)}</select><span class="error hidden" data-error="${name}" role="alert"></span></label>`}
function fieldErrorsReset(form){form.querySelectorAll('[aria-invalid]').forEach(x=>{x.removeAttribute('aria-invalid');x.removeAttribute('aria-describedby')});form.querySelectorAll('.field.invalid').forEach(x=>x.classList.remove('invalid'));form.querySelectorAll('[data-error]').forEach(x=>{x.classList.add('hidden');x.textContent=''})}
function fieldError(form,name,message){let field=form.querySelector(`[data-field="${CSS.escape(name)}"]`),error=field?.querySelector('[data-error]');field?.classList.add('invalid');const input=field?.querySelector('input,select,textarea');if(input){input.setAttribute('aria-invalid','true');if(error){error.id=`error-${name}`;input.setAttribute('aria-describedby',error.id)}}if(error){error.textContent=message;error.classList.remove('hidden')}else announce(message)}
const LEVELS={all:'Offen für alle',beginner:'Anfänger',advanced:'Fortgeschritten'};
function modalActivity(){
  const place=placeById(ui.modalData?.place);
  const study=place?.categories.includes('Bibliotheken');
  const category=study?'Bibliotheken':place?.categories.find(c=>SPORT_CATEGORIES.includes(c))||SPORT_CATEGORIES[0];
  const day=berlinTime.day();
  return `<h2>Aktivität erstellen</h2><p class="muted">Datum und Uhrzeit gelten für Europe/Berlin.</p>
  <form data-form="activity" id="activityForm"><div class="form-grid">
  ${selectField('type','Art des Treffens',['Sporttreffen','Lerntreffen'],study?'Lerntreffen':'Sporttreffen')}
  ${selectField('category','Kategorie / Sportart',study?['Bibliotheken']:SPORT_CATEGORIES,category)}
  ${field('title','Titel *','','required maxlength="90"','span-2')}
  ${field('description','Beschreibung (optional)','','textarea maxlength="800"','span-2')}
  <label class="field span-2" data-field="placeId">Ort *<select name="placeId" required>${placeOptions(category,place?.id)}</select><span class="error hidden" data-error="placeId" role="alert"></span></label>
  ${dateField('date','Datum *',day,true)}
  ${timeField('time','Beginn *',true)}
  ${offsetField('startOffset')}
  ${dateField('endDate','Enddatum (optional)')}
  ${timeField('endTime','Ende (optional)')}
  ${offsetField('endOffset')}
  ${field('maxParticipants','Maximale Teilnehmende *',8,'type="number" required min="2" max="50"')}
  ${field('meetingPoint','Genauer Treffpunkt *','','required maxlength="180"','span-2')}
  </div>
  <div id="sportFields" class="fieldset ${study?'hidden':''}"><div class="form-grid">${selectField('level','Niveau',Object.values(LEVELS),LEVELS.all)}</div></div>
  <div id="studyFields" class="fieldset ${study?'':'hidden'}"><div class="form-grid">${field('topic','Lernthema / Modul *','','maxlength="100"')}</div></div>
  <p class="notice">Die Teilnahme reserviert keine Fläche und keinen Raum. Der Host belegt den ersten Platz.</p>
  ${formFooter('Aktivität veröffentlichen')}</form>`;
}
function placeOptions(category,selected){
  const matches=realPlaces.filter(p=>p.categories.includes(category)).sort((a,b)=>a.name.localeCompare(b.name,'de'));
  return '<option value="">Ort auswählen</option>'+matches.map(p=>
    `<option value="${attr(p.id)}" ${p.id===selected?'selected':''}>${escapeHtml(p.name)} (${escapeHtml(p.district)})</option>`).join('');
}
function offsetField(name){
  return `<label class="field hidden" data-field="${name}">Zeit bei der Herbstumstellung<select name="${name}"></select><span class="error hidden" data-error="${name}" role="alert"></span></label>`;
}
function formFooter(label, extra=''){
  return `<p class="notice hidden" data-form-error role="alert"></p><div class="form-footer"><button class="btn" type="submit">${label}</button>${extra}${btn('close-modal','Abbrechen','btn secondary')}</div>`;
}
function modalLogin(){
  return `<h2>Anmelden</h2><form data-form="login" id="loginForm"><div class="form-grid">
    ${field('email','Hochschul-E-Mail *','','type="email" required autocomplete="username"','span-2')}
    ${field('password','Passwort *','','type="password" required autocomplete="current-password"','span-2')}
    </div>${formFooter('Anmelden',btn('register','Konto erstellen','btn secondary'))}</form>`;
}
function modalRegister(){
  return `<h2>Registrieren</h2><p class="notice">Geschlossener Testbetrieb. Verwende synthetische Angaben mit @stud.th-mannheim.de oder @stud.hs-mannheim.de.</p>
    <form data-form="register" id="registerForm"><div class="form-grid">
    ${field('displayName','Anzeigename *','','required autocomplete="off"')}
    ${dateField('birthDate','Geburtsdatum *','',true)}
    ${field('email','Hochschul-E-Mail *','','type="email" required autocomplete="username"','span-2')}
    ${field('password','Passwort * (15–128 Zeichen)','','type="password" required autocomplete="new-password"','span-2')}
    </div>${formFooter('Registrieren',btn('login','Zur Anmeldung','btn secondary'))}</form>`;
}
function showModal(){if(!ui.modal)return;document.querySelector('.modal-backdrop')?.remove();const templates={activity:modalActivity,login:modalLogin,register:modalRegister};
  const contents=templates[ui.modal]?.()||'';document.getElementById('app').inert=true;
  let backdrop=document.createElement('div');backdrop.className='modal-backdrop';backdrop.innerHTML=`<section class="modal-dialog" role="dialog" aria-modal="true" aria-labelledby="modalTitle"><div class="sectionrow"><span class="eyebrow">StadtConnect Mannheim</span>${btn('close-modal',`${icon('x')} Schließen`,'btn ghost sm modal-close')}</div>${contents}</section>`;
  backdrop.querySelector('h2')?.setAttribute('id','modalTitle');backdrop.addEventListener('click',ev=>{if(ev.target===backdrop)requestCloseModal()});addCharCounters(backdrop);document.body.appendChild(backdrop);
  document.body.style.overflow='hidden';requestAnimationFrame(()=>backdrop.querySelector('input,select,button')?.focus());
}
const GUARDED_FORMS=['activity'];
function modalFormState(){const form=document.querySelector('.modal-dialog form');if(form?.dataset.form!=='activity')return null;
  return JSON.stringify([...form.elements].filter(el=>el.name).map(el=>[el.name,el.type==='checkbox'||el.type==='radio'?el.checked:el.value]))}
function modalIsDirty(){return GUARDED_FORMS.includes(ui.modal)&&ui.formSnapshot!=null&&modalFormState()!==ui.formSnapshot}
function requestCloseModal(){if(formPending)return;if(modalIsDirty()&&!confirm('Änderungen verwerfen? Deine Eingaben in diesem Formular gehen verloren.'))return;closeModal()}
function addCharCounters(root){root.querySelectorAll('textarea[maxlength]').forEach(t=>{if(t.nextElementSibling?.classList.contains('char-count'))return;
  const c=document.createElement('small');c.className='char-count';c.setAttribute('aria-hidden','true');t.after(c);updateCharCounter(t)})}
function updateCharCounter(t){const c=t.nextElementSibling;if(!c?.classList.contains('char-count'))return;const n=t.value.length,max=t.maxLength;c.textContent=`${n} / ${max}`;c.classList.toggle('near-limit',n>=max*0.9)}
function openModal(mode,info={}){ui.modal=mode;ui.modalData=info;if(!document.querySelector('.modal-backdrop')?.contains(document.activeElement))ui.focusReturn=document.activeElement;showModal();ui.formSnapshot=modalFormState()}
function closeModal(restore=true){document.querySelector('.modal-backdrop')?.remove();document.body.style.overflow='';document.getElementById('app').inert=false;ui.modal=null;ui.modalData=null;ui.formSnapshot=null;if(restore){if(ui.focusReturn?.isConnected)ui.focusReturn.focus();else document.querySelector('.primary-cta')?.focus()}}
function updateActivityForm(){
  const form=document.getElementById('activityForm');
  const study=form.elements.type.value==='Lerntreffen';
  form.elements.category.innerHTML=options(study?['Bibliotheken']:SPORT_CATEGORIES);
  form.querySelector('#sportFields').classList.toggle('hidden',study);
  form.querySelector('#studyFields').classList.toggle('hidden',!study);
  updateActivityPlaceOptions();
}
function updateActivityPlaceOptions(){
  const form=document.getElementById('activityForm');
  const select=form.elements.placeId;
  select.innerHTML=placeOptions(form.elements.category.value,select.value);
}
function updateOffsetChoices(form){
  for(const [key,day,time] of [
    ['startOffset',dateInput.parse(form.elements.date.value),form.elements.time.value],
    ['endOffset',dateInput.parse((form.elements.endDate.value?form.elements.endDate:form.elements.date).value),form.elements.endTime.value]
  ]){
    const select=form.elements[key];
    const candidates=berlinTime.instants(day,time);
    select.closest('.field').classList.toggle('hidden',candidates.length!==2);
    const previous=select.value;
    select.replaceChildren(new Option('Zeitpunkt wählen',''),...candidates.map((value,index)=>
      new Option(index===0?'Erstes Vorkommen · Sommerzeit (MESZ)':'Zweites Vorkommen · Normalzeit (MEZ)',value)));
    select.value=candidates.includes(previous)?previous:'';
    select.required=candidates.length===2;
  }
}
function activityBody(form,f){
  function instant(day,time,field,offset){
    const choices=berlinTime.instants(day,time);
    if(choices.length===1)return choices[0];
    if(choices.includes(f[offset]))return f[offset];
    fieldError(form,choices.length?offset:field,choices.length?'Bitte ein Vorkommen auswählen.':'Diese Uhrzeit gibt es an diesem Berliner Kalendertag nicht.');
    return null;
  }
  const startsAt=instant(f.date,f.time,'time','startOffset');
  const endsAt=f.endTime?instant(f.endDate||f.date,f.endTime,'endTime','endOffset'):null;
  if(!startsAt||(f.endTime&&!endsAt))return;
  if(f.endDate&&!f.endTime){fieldError(form,'endTime','Bitte eine Endzeit eingeben.');return}
  if(endsAt&&endsAt<=startsAt){fieldError(form,'endTime','Das Ende muss nach dem Beginn liegen.');return}
  const study=f.type==='Lerntreffen';
  return {kind:study?'study':'sport',category:f.category,title:f.title.trim(),placeId:f.placeId,
    startsAt,endsAt,meetingPoint:f.meetingPoint.trim(),maxParticipants:Number(f.maxParticipants),
    ...(f.description.trim()?{description:f.description.trim()}:{}),
    ...(study?{topic:f.topic.trim()}:{level:Object.keys(LEVELS).find(key=>LEVELS[key]===f.level)})};
}

const ERROR_MESSAGES={
  AUTH_INVALID_CREDENTIALS:'E-Mail oder Passwort ist ungültig.',
  EMAIL_ALREADY_REGISTERED:'Für diese E-Mail ist bereits ein Konto registriert.',
  SESSION_LIMIT_REACHED:'Die maximale Anzahl aktiver Sitzungen ist erreicht.',
  AUTH_REQUIRED:'Bitte melde dich an.',
  AUTH_INVALID_TOKEN:'Deine Sitzung ist abgelaufen. Bitte melde dich erneut an.',
  SESSION_CHANGED:'Deine Sitzung hat sich geändert. Bitte prüfe die Aktion erneut.',
  ACTION_RETRY:'Die Sitzung wurde wiederhergestellt. Bitte löse die Aktion erneut aus.',
  AUTH_BUSY:'Die Sitzung wird gerade geprüft. Bitte warte einen Moment.',
  CSRF_REJECTED:'Die Anfrage wurde abgewiesen. Öffne StadtConnect über die konfigurierte Adresse.',
  VALIDATION_FAILED:'Bitte überprüfe die markierten Eingaben.',
  MEETUP_NOT_FOUND:'Dieses Treffen wurde nicht gefunden.',
  MEETUP_FULL:'Diese Aktivität ist ausgebucht.',
  ALREADY_JOINED:'Du nimmst bereits an dieser Aktivität teil.',
  MEETUP_STARTED:'Dieses Treffen hat bereits begonnen.',
  HOST_WITHDRAWAL_FORBIDDEN:'Als Host kannst du deine Teilnahme nicht zurückziehen.'
};
function apiMessage(error){
  if(error.status===429){
    const seconds=Number(error.retryAfter);
    return seconds>0?`Zu viele Anfragen. Versuche es in ${seconds} Sekunden erneut.`:'Zu viele Anfragen. Bitte versuche es später erneut.';
  }
  if(error.status===0&&!error.code)return 'Der Server ist nicht erreichbar. Bitte versuche es erneut.';
  if(error.status>=500)return 'Der Dienst ist vorübergehend nicht verfügbar. Bitte versuche es erneut.';
  return ERROR_MESSAGES[error.code]||'Die Anfrage konnte nicht abgeschlossen werden.';
}

async function loadActivityList(append=false){
  if(append&&(!list.cursor||list.loading))return;
  list.controller?.abort();
  const controller=new AbortController();
  list.controller=controller;
  const params=new URLSearchParams({limit:'24'});
  if(ui.actDistrict!==ALL_DISTRICTS)params.set('district',ui.actDistrict);
  if(ui.actCategory!=='Alle')params.set('category',ui.actCategory);
  if(ui.actDate)params.set('date',ui.actDate);
  if(ui.actQuick==='today')params.set('today','true');
  if(append)params.set('cursor',list.cursor);
  else {list.items=[];list.cursor=null}
  list.error='';
  list.loading=true;
  paintActivityResults();
  try{
    const result=await api.meetups(params,controller.signal);
    if(!controller.signal.aborted){
      list.items.push(...result.items);
      list.cursor=result.nextCursor;
    }
  }catch(error){
    if(!controller.signal.aborted)list.error=apiMessage(error);
  }finally{
    if(!controller.signal.aborted){
      list.loading=false;
      paintActivityResults();
    }
  }
}
async function refreshPreview(){
  preview.controller?.abort();
  const controller=new AbortController();
  preview.controller=controller;
  const params=new URLSearchParams({limit:'3'});
  if(ui.district!==ALL_DISTRICTS)params.set('district',ui.district);
  preview.loading=true;
  preview.items=[];
  preview.error='';
  const section=document.querySelector('.preview-section');
  if(section)section.outerHTML=discoverPreview();
  try{
    const result=await api.meetups(params,controller.signal);
    if(!controller.signal.aborted)preview.items=result.items;
  }catch(error){
    if(!controller.signal.aborted)preview.error=apiMessage(error);
  }finally{
    if(!controller.signal.aborted){
      preview.loading=false;
      const current=document.querySelector('.preview-section');
      if(current)current.outerHTML=discoverPreview();
    }
  }
}

async function loadActivityDetail(){
  detail.controller?.abort();
  const controller=new AbortController();
  detail.controller=controller;
  const id=ui.detail;
  const active=()=>!controller.signal.aborted&&ui.page==='Aktivitäten'&&ui.detail===id;
  Object.assign(detail,{item:null,own:null,error:'',ownError:'',loading:true});
  render();
  if(!/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(id)){
    detail.loading=false;
    detail.error=ERROR_MESSAGES.MEETUP_NOT_FOUND;
    render();
    return;
  }
  try{
    const result=await api.meetup(id,controller.signal);
    if(!active())return;
    detail.item=result;
  }catch(error){
    if(!active())return;
    detail.error=apiMessage(error);
  }
  detail.loading=false;
  render();
  if(api.account()&&detail.item){
    try{
      const own=await api.participation(id,controller.signal);
      if(active())detail.own=own;
    }catch(error){
      if(active()&&api.account())detail.ownError=apiMessage(error);
    }
  }
  if(active()&&detail.item&&api.account())render();
}
function refreshView(){
  detail.controller?.abort();
  if(ui.page==='Aktivitäten'){
    if(ui.detail){loadActivityDetail();return}
    loadActivityList();
  }
  if(ui.page==='Entdecken'&&!ui.detail)refreshPreview();
  render();
}
async function restoreSession(){
  if(restoreSession.pending)return;
  restoreSession.pending=true;
  authLoading=true;
  authError='';
  render();
  try{await api.restore()}
  catch(error){authError=apiMessage(error)}
  finally{
    restoreSession.pending=false;
    authLoading=false;
    if(ui.page==='Aktivitäten'&&ui.detail)loadActivityDetail();
    else if(ui.page==='Mein Profil')render();
  }
}

api.onSessionChange(reason=>{
  detail.own=null;
  detail.controller?.abort();
  const interruptedDraft=ui.modal==='activity';
  if(interruptedDraft)closeModal(false);
  if(reason==='expired')announce('Deine Sitzung ist abgelaufen. Bitte melde dich erneut an.');
  else if(reason==='restored'&&!authLoading)announce('Die Sitzung hat sich geändert. Bitte prüfe deine Aktion erneut.');
  if(ui.page==='Aktivitäten'&&ui.detail)loadActivityDetail();
  else if(ui.page==='Mein Profil'||interruptedDraft)render();
});

let formPending=false;
async function submitForm(form){
  if(formPending)return;
  fieldErrorsReset(form);
  const feedback=form.querySelector('[data-form-error]');
  feedback.classList.add('hidden');
  const data=Object.fromEntries(new FormData(form));
  if(!normalizeDateTime(form,data))return;
  const mode=form.dataset.form;
  const body=mode==='activity'?activityBody(form,data):data;
  if(!body)return;
  formPending=true;
  const button=form.querySelector('[type="submit"]');
  button.disabled=true;
  form.setAttribute('aria-busy','true');
  try{
    if(mode==='activity'){
      const created=await api.create(body);
      if(!form.isConnected)return;
      navigate('Aktivitäten',created.id);
      announce('Aktivität veröffentlicht.');
    }else if(mode==='register'){
      await api.register(body);
      closeModal();
      openModal('login');
      announce('Konto erstellt. Du kannst dich jetzt anmelden.');
    }else{
      await api.login(body);
      closeModal();
      if(ui.page==='Aktivitäten'&&ui.detail)render();
      else navigate('Mein Profil');
      announce('Angemeldet.');
    }
  }catch(error){
    if(!form.isConnected){
      announce(apiMessage(error));
      return;
    }
    for(const field of error.errors||[]){
      const name={startsAt:'time',endsAt:'endTime',kind:'type'}[field.field.slice(1)]||field.field.slice(1);
      if(field.location==='body'&&form.elements.namedItem(name))fieldError(form,name,field.message);
    }
    feedback.textContent=apiMessage(error);
    feedback.classList.remove('hidden');
  }finally{
    if(form.elements.password)form.elements.password.value='';
    formPending=false;
    button.disabled=false;
    form.removeAttribute('aria-busy');
  }
}
async function changeParticipation(action){
  if(participationPending||!api.account()||!detail.item)return;
  const id=detail.item.id;
  participationPending=true;
  render();
  try{
    if(action==='join')await api.join(id);
    else await api.withdraw(id);
    announce(action==='join'?'Teilnahme bestätigt.':'Teilnahme zurückgezogen.');
  }catch(error){announce(apiMessage(error))}
  finally{
    participationPending=false;
    if(ui.page==='Aktivitäten'&&ui.detail===id)loadActivityDetail();
    else if(ui.page==='Aktivitäten'&&!ui.detail)loadActivityList();
    else if(ui.page==='Entdecken'&&!ui.detail)refreshPreview();
  }
}

async function logout(){
  if(logoutPending)return;
  logoutPending=true;
  render();
  try{await api.logout();announce('Abgemeldet.')}
  catch(error){announce(`Abmeldung nicht bestätigt. ${apiMessage(error)}`)}
  finally{logoutPending=false;render()}
}
function performAction(action,data){
  if(formPending)return;
  switch(action){
    case 'navigate':navigate(data.page);break;
    case 'details-place':navigate('Entdecken',data.id);break;
    case 'details-activity':navigate('Aktivitäten',data.id);break;
    case 'show-place-map':ui.mobileMode='map';ui.selectedPlace=data.id;navigate('Entdecken');focusPlaceOnMap(data.id);document.getElementById('mapArea')?.scrollIntoView({block:'start'});break;
    case 'focus-place':focusPlaceOnMap(data.id);break;
    case 'reload-places':if(!placesLoading)loadPlaces();break;
    case 'toggle-category':ui.selectedCats.has(data.category)?ui.selectedCats.delete(data.category):ui.selectedCats.add(data.category);updatePlaceFilters();break;
    case 'reset-place-filters':
      ui.selectedPlace=null;ui.placeQuery='';ui.district=ALL_DISTRICTS;ui.selectedCats.clear();
      document.getElementById('placeSearch').value='';
      document.querySelector('[data-filter="place-district"]').value=ALL_DISTRICTS;
      updatePlaceFilters();refreshPreview();break;
    case 'mobile-mode':
      ui.mobileMode=data.mode;
      for(const el of document.querySelectorAll('.maparea,.listarea'))el.classList.toggle('mobile-off',(el.classList.contains('maparea')?data.mode==='list':data.mode==='map'));
      document.querySelectorAll('[data-action="mobile-mode"]').forEach(b=>{b.className=b.dataset.mode===data.mode?'btn':'btn secondary';b.setAttribute('aria-pressed',String(b.dataset.mode===data.mode))});
      if(data.mode==='map')setTimeout(()=>leafletMap?.invalidateSize(),50);
      break;
    case 'reset-activity-filters':
      Object.assign(ui,{activityQuery:'',actDistrict:ALL_DISTRICTS,actCategory:'Alle',actDate:'',actSpots:false,actQuick:''});
      clearActivityFilters();loadActivityList();render();break;
    case 'activity-quick':
      ui.actQuick=ui.actQuick===data.mode?'':data.mode;
      if(ui.actQuick)ui.actDate='';
      saveActivityFilters();loadActivityList();render();
      document.querySelector(`[data-action="activity-quick"][data-mode="${data.mode}"]`)?.focus();
      break;
    case 'retry-list':loadActivityList(Boolean(list.cursor));break;
    case 'more-activities':loadActivityList(true);break;
    case 'retry-view':refreshView();break;
    case 'retry-session':restoreSession();break;
    case 'new-activity':
      if(authLoading){announce('Sitzung wird geprüft …');break}
      if(authError){navigate('Mein Profil');break}
      if(!api.account()){openModal('login');break}
      if(!realPlaces.length){navigate('Entdecken');announce(placesLoading?'Orte werden geladen …':placesError||'Es sind keine Orte verfügbar.');break}
      openModal('activity',{place:data.place});break;
    case 'close-modal':requestCloseModal();break;
    case 'login':if(!authLoading&&!logoutPending)openModal('login');break;
    case 'register':if(!authLoading)openModal('register');break;
    case 'logout':logout();break;
    case 'join':case 'withdraw':changeParticipation(action);break;
    case 'copy-link':copyCurrentLink();break;
  }
}
document.addEventListener('click',ev=>{
  const button=ev.target.closest('[data-action]');if(!button){const row=ev.target.closest('[data-place-card]');if(row)focusPlaceOnMap(row.dataset.placeCard);return}
  ev.preventDefault();performAction(button.dataset.action,button.dataset);
});
document.addEventListener('input',ev=>{
  const target=ev.target;if(target.matches?.('textarea[maxlength]'))updateCharCounter(target);
  const form=target.closest('#activityForm');
  if(form&&['date','time','endDate','endTime'].includes(target.name))updateOffsetChoices(form);
  switch(target.dataset.filter){
    case 'place-query':ui.placeQuery=target.value;updatePlaceFilters();break;
    case 'activity-query':ui.activityQuery=target.value;saveActivityFilters();paintActivityResults();break;
  }
});
document.addEventListener('change',ev=>{
  let t=ev.target;
  switch(t.dataset.filter){
    case 'district-outlines':ui.showBoundaries=t.checked;saveMapFilters();if(leafletMap&&boundaryLayer){if(t.checked)boundaryLayer.addTo(leafletMap);else leafletMap.removeLayer(boundaryLayer)}break;
    case 'place-district':ui.district=t.value;updatePlaceFilters();refreshPreview();break;
    case 'activity-district':ui.actDistrict=t.value;break;
    case 'activity-category':ui.actCategory=t.value;break;
    case 'activity-date':{
      const date=readLocalDate(t);
      const field=t.closest('.date-field');
      fieldErrorsReset(field);
      field.classList.remove('invalid');
      if(date===null){
        fieldError(field.parentElement,t.name,'Bitte gib ein gültiges Datum im Format TT.MM.JJJJ ein.');
        return;
      }
      ui.actDate=date;
      if(ui.actQuick&&date){ui.actQuick='';saveActivityFilters();loadActivityList();render();return}
      break;
    }
    case 'activity-spots':ui.actSpots=t.checked;break;
  }
  if(t.dataset.filter?.startsWith('activity-')){saveActivityFilters();if(t.dataset.filter==='activity-spots')paintActivityResults();else loadActivityList()}
  let form=t.closest('#activityForm');if(form){
    if(t.name==='type')updateActivityForm();
    if(t.name==='category')updateActivityPlaceOptions();
  }
});
document.addEventListener('submit',ev=>{
  const form=ev.target;if(!form.dataset.form)return;ev.preventDefault();
  submitForm(form);
});
document.addEventListener('keydown',ev=>{
  if(ev.key==='Escape'&&ui.modal){ev.preventDefault();requestCloseModal();return}
  if(ui.modal&&ev.key==='Tab'){
    let dialog=document.querySelector('.modal-dialog'),focusables=[...dialog.querySelectorAll('button:not(:disabled),a[href],input:not(:disabled),select:not(:disabled),textarea:not(:disabled),summary')].filter(x=>x.getClientRects().length);
    if(focusables.length){let first=focusables[0],last=focusables.at(-1);if(ev.shiftKey&&document.activeElement===first){ev.preventDefault();last.focus()}else if(!ev.shiftKey&&document.activeElement===last){ev.preventDefault();first.focus()}}
    return;
  }
  if((ev.key==='Enter'||ev.key===' ')&&ev.target.matches('[data-place-card]')&&ev.target===document.activeElement){ev.preventDefault();focusPlaceOnMap(ev.target.dataset.placeCard)}
});
document.addEventListener('toggle',ev=>{if(ev.target.id==='discoverFilters')ui.filtersOpen=ev.target.open},true);
{const start=routeFromHash();if(start){ui.page=start.page;ui.detail=start.detail}else{try{history.replaceState(null,'',hashFor(ui.page,ui.detail))}catch{}}}
window.addEventListener('hashchange',()=>{const r=routeFromHash();if(!r){try{history.replaceState(null,'',hashFor(ui.page,ui.detail))}catch{}return}if(r.page===ui.page&&r.detail===ui.detail)return;navigate(r.page,r.detail,true)});
if(ui.page==='Entdecken'&&!ui.detail)refreshPreview();
if(ui.page==='Aktivitäten'&&!ui.detail)loadActivityList();
restoreSession();
loadPlaces();
