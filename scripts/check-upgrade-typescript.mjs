import {readFileSync,realpathSync} from 'node:fs';
import ts from 'typescript';
import path from 'node:path';
import {inspectProject} from './typescript/check.mjs';

/**
 * Check lexical containment even when an unsupported relative import target is absent from the copy.
 */
function inside(root,file) {
  const relative=path.relative(root,file);
  return relative==='' || (relative!=='..' && !relative.startsWith('..'+path.sep) && !path.isAbsolute(relative));
}

/**
 * Recognize out-of-package imports and triple-slash paths through TypeScript's own preprocessing API.
 */
function outsideReference(files,root) {
  for(const file of files) {
    const source=realpathSync(file.path);
    if(!inside(root,source) || !/\.[cm]?[jt]sx?$/.test(source)) continue;
    const parsed=ts.preProcessFile(readFileSync(source,'utf8'),true,true);
    const paths=[...parsed.referencedFiles,...parsed.importedFiles.filter(f=>f.fileName.startsWith('.') || path.isAbsolute(f.fileName))];
    if(paths.some(f=>!inside(root,path.resolve(path.dirname(source),f.fileName)))) return source;
  }
}

/**
 * Build compiler package checks from the independently installed side's exact lockfile.
 */
function check(project) {
  const lock=JSON.parse(readFileSync(path.join(project,'package-lock.json'),'utf8'));
  const packages=Object.entries(lock.packages).map(([location,p]) => {
    const name=p.name ?? (location ? location.split('node_modules/').at(-1) : lock.name);
    return {location,name,version:p.version};
  });
  const result=inspectProject({project,lock_root:project,packages});
  const root=realpathSync(project);
  const library=path.dirname(path.dirname(realpathSync(ts.getDefaultLibFilePath({}))));
  const outside=result.files.filter(file=>![root,library].some(base=>inside(base,realpathSync(file.path))));
  const relative=outsideReference(result.files,root);
  if(outside.length || relative) {
    return {...result,status:'unknown',message:'Compiler inputs reference paths outside the disposable project and trusted TypeScript installation: '+(relative ?? outside.slice(0,3).map(f=>f.path).join(', '))};
  }
  return result;
}
try {console.log(JSON.stringify(check(path.resolve(process.argv[2]))));}
catch(error){console.error(`Upgrade compiler check failed: ${error.message}`);process.exitCode=1;}
