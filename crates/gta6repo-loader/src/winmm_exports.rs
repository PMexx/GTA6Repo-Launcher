//! Multimedia timer & audio API wrapper forwarding to system winmm.dll.

use std::ffi::c_void;
use std::mem::transmute;
use std::sync::OnceLock;

type HMODULE = *mut c_void;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemDirectoryW(lpBuffer: *mut u16, uSize: u32) -> u32;
    fn LoadLibraryW(lpLibFileName: *const u16) -> HMODULE;
    fn GetProcAddress(hModule: HMODULE, lpProcName: *const u8) -> *mut c_void;
}

static REAL_WINMM: OnceLock<usize> = OnceLock::new();

fn real_winmm() -> HMODULE {
    (*REAL_WINMM.get_or_init(|| unsafe {
        let mut buf = [0u16; 512];
        let n = GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) as usize;
        let dir = if n > 0 { String::from_utf16_lossy(&buf[..n]) } else { r"C:\Windows\System32".to_string() };
        let full: Vec<u16> = format!("{}\\winmm.dll\0", dir.trim_end_matches('\\')).encode_utf16().collect();
        LoadLibraryW(full.as_ptr()) as usize
    })) as HMODULE
}

fn resolve_ord(ord: u16) -> Option<*mut c_void> {
    let h = real_winmm();
    if h.is_null() { return None; }
    let p = unsafe { GetProcAddress(h, ord as usize as *const u8) };
    if p.is_null() { None } else { Some(p) }
}

fn resolve_name(name: &[u8]) -> Option<*mut c_void> {
    let h = real_winmm();
    if h.is_null() { return None; }
    let p = unsafe { GetProcAddress(h, name.as_ptr()) };
    if p.is_null() { None } else { Some(p) }
}

type Fn8 = unsafe extern "system" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize;

macro_rules! winmm_fn {
    ($ident:ident, $cstr:literal) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "system" fn $ident(a0: usize, a1: usize, a2: usize, a3: usize, a4: usize, a5: usize, a6: usize, a7: usize) -> usize {
            static FP: OnceLock<Option<Fn8>> = OnceLock::new();
            match *FP.get_or_init(|| resolve_name($cstr).map(|p| unsafe { transmute(p) })) {
                Some(f) => unsafe { f(a0, a1, a2, a3, a4, a5, a6, a7) },
                None => 0,
            }
        }
    };
}

#[unsafe(no_mangle)] pub unsafe extern "system" fn winmm_ord2(a0: usize, a1: usize, a2: usize, a3: usize, a4: usize, a5: usize, a6: usize, a7: usize) -> usize { static FP: OnceLock<Option<Fn8>> = OnceLock::new(); match *FP.get_or_init(|| resolve_ord(2).map(|p| unsafe { transmute(p) })) { Some(f) => unsafe { f(a0, a1, a2, a3, a4, a5, a6, a7) }, None => 0 } }
winmm_fn!(mciExecute, b"mciExecute\0");
winmm_fn!(CloseDriver, b"CloseDriver\0");
winmm_fn!(DefDriverProc, b"DefDriverProc\0");
winmm_fn!(DriverCallback, b"DriverCallback\0");
winmm_fn!(DrvGetModuleHandle, b"DrvGetModuleHandle\0");
winmm_fn!(GetDriverModuleHandle, b"GetDriverModuleHandle\0");
winmm_fn!(OpenDriver, b"OpenDriver\0");
winmm_fn!(PlaySound, b"PlaySound\0");
winmm_fn!(PlaySoundA, b"PlaySoundA\0");
winmm_fn!(PlaySoundW, b"PlaySoundW\0");
winmm_fn!(SendDriverMessage, b"SendDriverMessage\0");
winmm_fn!(WOWAppExit, b"WOWAppExit\0");
winmm_fn!(auxGetDevCapsA, b"auxGetDevCapsA\0");
winmm_fn!(auxGetDevCapsW, b"auxGetDevCapsW\0");
winmm_fn!(auxGetNumDevs, b"auxGetNumDevs\0");
winmm_fn!(auxGetVolume, b"auxGetVolume\0");
winmm_fn!(auxOutMessage, b"auxOutMessage\0");
winmm_fn!(auxSetVolume, b"auxSetVolume\0");
winmm_fn!(joyConfigChanged, b"joyConfigChanged\0");
winmm_fn!(joyGetDevCapsA, b"joyGetDevCapsA\0");
winmm_fn!(joyGetDevCapsW, b"joyGetDevCapsW\0");
winmm_fn!(joyGetNumDevs, b"joyGetNumDevs\0");
winmm_fn!(joyGetPos, b"joyGetPos\0");
winmm_fn!(joyGetPosEx, b"joyGetPosEx\0");
winmm_fn!(joyGetThreshold, b"joyGetThreshold\0");
winmm_fn!(joyReleaseCapture, b"joyReleaseCapture\0");
winmm_fn!(joySetCapture, b"joySetCapture\0");
winmm_fn!(joySetThreshold, b"joySetThreshold\0");
winmm_fn!(mciDriverNotify, b"mciDriverNotify\0");
winmm_fn!(mciDriverYield, b"mciDriverYield\0");
winmm_fn!(mciFreeCommandResource, b"mciFreeCommandResource\0");
winmm_fn!(mciGetCreatorTask, b"mciGetCreatorTask\0");
winmm_fn!(mciGetDeviceIDA, b"mciGetDeviceIDA\0");
winmm_fn!(mciGetDeviceIDFromElementIDA, b"mciGetDeviceIDFromElementIDA\0");
winmm_fn!(mciGetDeviceIDFromElementIDW, b"mciGetDeviceIDFromElementIDW\0");
winmm_fn!(mciGetDeviceIDW, b"mciGetDeviceIDW\0");
winmm_fn!(mciGetDriverData, b"mciGetDriverData\0");
winmm_fn!(mciGetErrorStringA, b"mciGetErrorStringA\0");
winmm_fn!(mciGetErrorStringW, b"mciGetErrorStringW\0");
winmm_fn!(mciGetYieldProc, b"mciGetYieldProc\0");
winmm_fn!(mciLoadCommandResource, b"mciLoadCommandResource\0");
winmm_fn!(mciSendCommandA, b"mciSendCommandA\0");
winmm_fn!(mciSendCommandW, b"mciSendCommandW\0");
winmm_fn!(mciSendStringA, b"mciSendStringA\0");
winmm_fn!(mciSendStringW, b"mciSendStringW\0");
winmm_fn!(mciSetDriverData, b"mciSetDriverData\0");
winmm_fn!(mciSetYieldProc, b"mciSetYieldProc\0");
winmm_fn!(midiConnect, b"midiConnect\0");
winmm_fn!(midiDisconnect, b"midiDisconnect\0");
winmm_fn!(midiInAddBuffer, b"midiInAddBuffer\0");
winmm_fn!(midiInClose, b"midiInClose\0");
winmm_fn!(midiInGetDevCapsA, b"midiInGetDevCapsA\0");
winmm_fn!(midiInGetDevCapsW, b"midiInGetDevCapsW\0");
winmm_fn!(midiInGetErrorTextA, b"midiInGetErrorTextA\0");
winmm_fn!(midiInGetErrorTextW, b"midiInGetErrorTextW\0");
winmm_fn!(midiInGetID, b"midiInGetID\0");
winmm_fn!(midiInGetNumDevs, b"midiInGetNumDevs\0");
winmm_fn!(midiInMessage, b"midiInMessage\0");
winmm_fn!(midiInOpen, b"midiInOpen\0");
winmm_fn!(midiInPrepareHeader, b"midiInPrepareHeader\0");
winmm_fn!(midiInReset, b"midiInReset\0");
winmm_fn!(midiInStart, b"midiInStart\0");
winmm_fn!(midiInStop, b"midiInStop\0");
winmm_fn!(midiInUnprepareHeader, b"midiInUnprepareHeader\0");
winmm_fn!(midiOutCacheDrumPatches, b"midiOutCacheDrumPatches\0");
winmm_fn!(midiOutCachePatches, b"midiOutCachePatches\0");
winmm_fn!(midiOutClose, b"midiOutClose\0");
winmm_fn!(midiOutGetDevCapsA, b"midiOutGetDevCapsA\0");
winmm_fn!(midiOutGetDevCapsW, b"midiOutGetDevCapsW\0");
winmm_fn!(midiOutGetErrorTextA, b"midiOutGetErrorTextA\0");
winmm_fn!(midiOutGetErrorTextW, b"midiOutGetErrorTextW\0");
winmm_fn!(midiOutGetID, b"midiOutGetID\0");
winmm_fn!(midiOutGetNumDevs, b"midiOutGetNumDevs\0");
winmm_fn!(midiOutGetVolume, b"midiOutGetVolume\0");
winmm_fn!(midiOutLongMsg, b"midiOutLongMsg\0");
winmm_fn!(midiOutMessage, b"midiOutMessage\0");
winmm_fn!(midiOutOpen, b"midiOutOpen\0");
winmm_fn!(midiOutPrepareHeader, b"midiOutPrepareHeader\0");
winmm_fn!(midiOutReset, b"midiOutReset\0");
winmm_fn!(midiOutSetVolume, b"midiOutSetVolume\0");
winmm_fn!(midiOutShortMsg, b"midiOutShortMsg\0");
winmm_fn!(midiOutUnprepareHeader, b"midiOutUnprepareHeader\0");
winmm_fn!(midiStreamClose, b"midiStreamClose\0");
winmm_fn!(midiStreamOpen, b"midiStreamOpen\0");
winmm_fn!(midiStreamOut, b"midiStreamOut\0");
winmm_fn!(midiStreamPause, b"midiStreamPause\0");
winmm_fn!(midiStreamPosition, b"midiStreamPosition\0");
winmm_fn!(midiStreamProperty, b"midiStreamProperty\0");
winmm_fn!(midiStreamRestart, b"midiStreamRestart\0");
winmm_fn!(midiStreamStop, b"midiStreamStop\0");
winmm_fn!(mixerClose, b"mixerClose\0");
winmm_fn!(mixerGetControlDetailsA, b"mixerGetControlDetailsA\0");
winmm_fn!(mixerGetControlDetailsW, b"mixerGetControlDetailsW\0");
winmm_fn!(mixerGetDevCapsA, b"mixerGetDevCapsA\0");
winmm_fn!(mixerGetDevCapsW, b"mixerGetDevCapsW\0");
winmm_fn!(mixerGetID, b"mixerGetID\0");
winmm_fn!(mixerGetLineControlsA, b"mixerGetLineControlsA\0");
winmm_fn!(mixerGetLineControlsW, b"mixerGetLineControlsW\0");
winmm_fn!(mixerGetLineInfoA, b"mixerGetLineInfoA\0");
winmm_fn!(mixerGetLineInfoW, b"mixerGetLineInfoW\0");
winmm_fn!(mixerGetNumDevs, b"mixerGetNumDevs\0");
winmm_fn!(mixerMessage, b"mixerMessage\0");
winmm_fn!(mixerOpen, b"mixerOpen\0");
winmm_fn!(mixerSetControlDetails, b"mixerSetControlDetails\0");
winmm_fn!(mmDrvInstall, b"mmDrvInstall\0");
winmm_fn!(mmGetCurrentTask, b"mmGetCurrentTask\0");
winmm_fn!(mmTaskBlock, b"mmTaskBlock\0");
winmm_fn!(mmTaskCreate, b"mmTaskCreate\0");
winmm_fn!(mmTaskSignal, b"mmTaskSignal\0");
winmm_fn!(mmTaskYield, b"mmTaskYield\0");
winmm_fn!(mmioAdvance, b"mmioAdvance\0");
winmm_fn!(mmioAscend, b"mmioAscend\0");
winmm_fn!(mmioClose, b"mmioClose\0");
winmm_fn!(mmioCreateChunk, b"mmioCreateChunk\0");
winmm_fn!(mmioDescend, b"mmioDescend\0");
winmm_fn!(mmioFlush, b"mmioFlush\0");
winmm_fn!(mmioGetInfo, b"mmioGetInfo\0");
winmm_fn!(mmioInstallIOProcA, b"mmioInstallIOProcA\0");
winmm_fn!(mmioInstallIOProcW, b"mmioInstallIOProcW\0");
winmm_fn!(mmioOpenA, b"mmioOpenA\0");
winmm_fn!(mmioOpenW, b"mmioOpenW\0");
winmm_fn!(mmioRead, b"mmioRead\0");
winmm_fn!(mmioRenameA, b"mmioRenameA\0");
winmm_fn!(mmioRenameW, b"mmioRenameW\0");
winmm_fn!(mmioSeek, b"mmioSeek\0");
winmm_fn!(mmioSendMessage, b"mmioSendMessage\0");
winmm_fn!(mmioSetBuffer, b"mmioSetBuffer\0");
winmm_fn!(mmioSetInfo, b"mmioSetInfo\0");
winmm_fn!(mmioStringToFOURCCA, b"mmioStringToFOURCCA\0");
winmm_fn!(mmioStringToFOURCCW, b"mmioStringToFOURCCW\0");
winmm_fn!(mmioWrite, b"mmioWrite\0");
winmm_fn!(mmsystemGetVersion, b"mmsystemGetVersion\0");
winmm_fn!(sndPlaySoundA, b"sndPlaySoundA\0");
winmm_fn!(sndPlaySoundW, b"sndPlaySoundW\0");
winmm_fn!(timeBeginPeriod, b"timeBeginPeriod\0");
winmm_fn!(timeEndPeriod, b"timeEndPeriod\0");
winmm_fn!(timeGetDevCaps, b"timeGetDevCaps\0");
winmm_fn!(timeGetSystemTime, b"timeGetSystemTime\0");
winmm_fn!(timeGetTime, b"timeGetTime\0");
winmm_fn!(timeKillEvent, b"timeKillEvent\0");
winmm_fn!(timeSetEvent, b"timeSetEvent\0");
winmm_fn!(waveInAddBuffer, b"waveInAddBuffer\0");
winmm_fn!(waveInClose, b"waveInClose\0");
winmm_fn!(waveInGetDevCapsA, b"waveInGetDevCapsA\0");
winmm_fn!(waveInGetDevCapsW, b"waveInGetDevCapsW\0");
winmm_fn!(waveInGetErrorTextA, b"waveInGetErrorTextA\0");
winmm_fn!(waveInGetErrorTextW, b"waveInGetErrorTextW\0");
winmm_fn!(waveInGetID, b"waveInGetID\0");
winmm_fn!(waveInGetNumDevs, b"waveInGetNumDevs\0");
winmm_fn!(waveInGetPosition, b"waveInGetPosition\0");
winmm_fn!(waveInMessage, b"waveInMessage\0");
winmm_fn!(waveInOpen, b"waveInOpen\0");
winmm_fn!(waveInPrepareHeader, b"waveInPrepareHeader\0");
winmm_fn!(waveInReset, b"waveInReset\0");
winmm_fn!(waveInStart, b"waveInStart\0");
winmm_fn!(waveInStop, b"waveInStop\0");
winmm_fn!(waveInUnprepareHeader, b"waveInUnprepareHeader\0");
winmm_fn!(waveOutBreakLoop, b"waveOutBreakLoop\0");
winmm_fn!(waveOutClose, b"waveOutClose\0");
winmm_fn!(waveOutGetDevCapsA, b"waveOutGetDevCapsA\0");
winmm_fn!(waveOutGetDevCapsW, b"waveOutGetDevCapsW\0");
winmm_fn!(waveOutGetErrorTextA, b"waveOutGetErrorTextA\0");
winmm_fn!(waveOutGetErrorTextW, b"waveOutGetErrorTextW\0");
winmm_fn!(waveOutGetID, b"waveOutGetID\0");
winmm_fn!(waveOutGetNumDevs, b"waveOutGetNumDevs\0");
winmm_fn!(waveOutGetPitch, b"waveOutGetPitch\0");
winmm_fn!(waveOutGetPlaybackRate, b"waveOutGetPlaybackRate\0");
winmm_fn!(waveOutGetPosition, b"waveOutGetPosition\0");
winmm_fn!(waveOutGetVolume, b"waveOutGetVolume\0");
winmm_fn!(waveOutMessage, b"waveOutMessage\0");
winmm_fn!(waveOutOpen, b"waveOutOpen\0");
winmm_fn!(waveOutPause, b"waveOutPause\0");
winmm_fn!(waveOutPrepareHeader, b"waveOutPrepareHeader\0");
winmm_fn!(waveOutReset, b"waveOutReset\0");
winmm_fn!(waveOutRestart, b"waveOutRestart\0");
winmm_fn!(waveOutSetPitch, b"waveOutSetPitch\0");
winmm_fn!(waveOutSetPlaybackRate, b"waveOutSetPlaybackRate\0");
winmm_fn!(waveOutSetVolume, b"waveOutSetVolume\0");
winmm_fn!(waveOutUnprepareHeader, b"waveOutUnprepareHeader\0");
winmm_fn!(waveOutWrite, b"waveOutWrite\0");
