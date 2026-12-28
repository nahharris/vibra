"""Apply only to a disposable copy at step 9 or 12."""
from pathlib import Path
import sys

root=Path(sys.argv[1])/'crates'
def marker(name):
    return 'eprintln!("phase '+name+' {}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());\n'
def instrument(path,anchor,marks,changes=()):
    path=root/path
    text=path.read_text()
    start=text.index(anchor)
    head,text=text[:start],text[start:]
    for a,b in changes:
        assert a in text,a
        text=text.replace(a,b,1)
    for key,name in marks:
        assert key in text,key
        text=text.replace(key,marker(name)+key,1)
    path.write_text(head+text,newline='\n')
instrument('vibra-cli/src/build/session.rs','fn request(',[
 ('let capture =','begin'),('let (target, reused)','captured'),('let exit =','prepared'),('Ok(\n        json!', 'done')])
instrument('vibra-build/src/pipeline.rs','fn target_object(',[
 ('let program =','lower'),('let proof =','verify'),('let lowered =','metadata'),('let origins =','origins'),('let object =','emit'),('Ok((object, inputs))','object')])
instrument('vibra-codegen/src/emit.rs','fn build(',[
 ('for (function, id)','functions'),('drop(services);','descriptor'),('let bytes = module.finish','serialize')])
if 'fn stage_runtime(' in (root/'vibra-build/src/pair.rs').read_text():
    # Do not log inside the concurrent task. The interval between completion
    # of object generation and the PE writer includes remaining join time.
    instrument('vibra-build/src/pair.rs','fn worker_image(',[
        ('let image =','pe'),('files.create_file(&output','write'),
        ('embedded(&image','reread'),('for (path, bytes) in [','embedded'),('Ok(output)','ready')],
        [('            return Err(mismatch("worker inputs changed in staging"));\n        }',
          '            return Err(mismatch("worker inputs changed in staging"));\n        }\n        eprintln!("phase {} {}",path.file_name().unwrap().to_str().unwrap(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());')])
else:
    instrument('vibra-build/src/pair.rs','fn worker_image(',[
     ('let installed =','package'),('let pin =','digest'),('let work =','directories'),('for (path, bytes) in staged','inputs'),('let image =','pe'),('files.create_file(&output','write'),('embedded(&image','reread'),('for (path, bytes) in staged {\n        if','embedded'),('Ok(output)','ready')],
     [('            return Err(mismatch("worker inputs changed in staging"));\n        }',
       '            return Err(mismatch("worker inputs changed in staging"));\n        }\n        eprintln!("phase {} {}",path.file_name().unwrap().to_str().unwrap(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());')])
instrument('vibra-build/src/system.rs','pub fn run_worker(',[
 ('let mut child =','spawn'),('child.wait()', 'spawned'),('let cleanup =','cleanup')],
 [('Command::new(&image)','let mut child = Command::new(&image)'),('.status()', '.spawn().unwrap();\n        child.wait()')])
instrument('vibra-nexus-bridge/src/launcher.rs','pub(crate) fn launch_admitted',[
 ('let program = generated.admitted();','admitted'),('let driver = |plan:', 'entered'),('status_for_trace\n}', 'finished')],
 [('exit_status(&unsafe { run_system(program, driver, stderr) })','let status_for_trace = exit_status(&unsafe { run_system(program, driver, stderr) });\n    status_for_trace')])
