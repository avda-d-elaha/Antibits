use crate::diagnostics::AppErrorPayload;

/// Native Windows DPAPI (Data Protection API) wrapper using `crypt32.dll` (`CryptProtectData` /
/// `CryptUnprotectData`). Encrypts secrets scoped strictly to the current Windows user account
/// without any external crates or plaintext secret storage on disk.
const ENTROPY_BYTES: &[u8] = b"Antibits.DPAPI.Vault.v1";

#[cfg(target_os = "windows")]
mod win_dpapi {
    use super::ENTROPY_BYTES;
    use crate::diagnostics::AppErrorPayload;
    use std::ffi::c_void;
    use std::ptr;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    pub fn protect(plaintext: &[u8]) -> Result<Vec<u8>, AppErrorPayload> {
        let mut input_buf = plaintext.to_vec();
        let mut entropy_buf = ENTROPY_BYTES.to_vec();
        let in_blob = DataBlob {
            cb_data: input_buf.len() as u32,
            pb_data: input_buf.as_mut_ptr(),
        };
        let entropy_blob = DataBlob {
            cb_data: entropy_buf.len() as u32,
            pb_data: entropy_buf.as_mut_ptr(),
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };

        let ok = unsafe {
            CryptProtectData(
                &in_blob,
                ptr::null(),
                &entropy_blob,
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok == 0 || out_blob.pb_data.is_null() {
            return Err(AppErrorPayload::new(
                "DPAPI_PROTECT_FAILED",
                "Windows Data Protection API failed to encrypt the credential.",
                "CryptProtectData returned FALSE.",
                "Verify your Windows user profile cryptographic store is healthy.",
                false,
            ));
        }

        let encrypted =
            unsafe { std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize) }
                .to_vec();
        unsafe {
            LocalFree(out_blob.pb_data.cast::<c_void>());
        }
        Ok(encrypted)
    }

    pub fn unprotect(ciphertext: &[u8]) -> Result<Vec<u8>, AppErrorPayload> {
        let mut cipher_buf = ciphertext.to_vec();
        let mut entropy_buf = ENTROPY_BYTES.to_vec();
        let in_blob = DataBlob {
            cb_data: cipher_buf.len() as u32,
            pb_data: cipher_buf.as_mut_ptr(),
        };
        let entropy_blob = DataBlob {
            cb_data: entropy_buf.len() as u32,
            pb_data: entropy_buf.as_mut_ptr(),
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };

        let ok = unsafe {
            CryptUnprotectData(
                &in_blob,
                ptr::null_mut(),
                &entropy_blob,
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok == 0 || out_blob.pb_data.is_null() {
            return Err(AppErrorPayload::new(
                "DPAPI_UNPROTECT_FAILED",
                "Windows Data Protection API could not decrypt this protected secret.",
                "CryptUnprotectData returned FALSE (wrong user profile or tampered blob).",
                "Re-enter the credential under the current Windows user account.",
                false,
            ));
        }

        let decrypted =
            unsafe { std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize) }
                .to_vec();
        unsafe {
            LocalFree(out_blob.pb_data.cast::<c_void>());
        }
        Ok(decrypted)
    }
}

pub fn dpapi_protect(plaintext: &[u8]) -> Result<Vec<u8>, AppErrorPayload> {
    #[cfg(target_os = "windows")]
    {
        win_dpapi::protect(plaintext)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (plaintext, ENTROPY_BYTES);
        Err(AppErrorPayload::new(
            "DPAPI_UNSUPPORTED_OS",
            "Windows DPAPI vault is only available on Windows.",
            "Non-Windows build target.",
            "Use platform keychain on non-Windows targets.",
            false,
        ))
    }
}

pub fn dpapi_unprotect(ciphertext: &[u8]) -> Result<Vec<u8>, AppErrorPayload> {
    #[cfg(target_os = "windows")]
    {
        win_dpapi::unprotect(ciphertext)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = ciphertext;
        Err(AppErrorPayload::new(
            "DPAPI_UNSUPPORTED_OS",
            "Windows DPAPI vault is only available on Windows.",
            "Non-Windows build target.",
            "Use platform keychain on non-Windows targets.",
            false,
        ))
    }
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;

    #[test]
    fn dpapi_round_trip_encrypts_and_detects_tampering() {
        let secret = b"antibits-local-test-token-2026";
        let blob = dpapi_protect(secret).expect("dpapi protect");
        assert_ne!(blob.as_slice(), secret);
        assert!(blob.len() > secret.len());

        let restored = dpapi_unprotect(&blob).expect("dpapi unprotect");
        assert_eq!(restored.as_slice(), secret);

        // Tampering a ciphertext byte must fail decryption
        let mut tampered = blob.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xFF;
        assert!(dpapi_unprotect(&tampered).is_err());
    }
}
