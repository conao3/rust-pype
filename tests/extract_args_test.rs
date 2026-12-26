#[test]
fn binds_names_from_another_crate() -> Result<(), ()> {
    let a = vec![Ok::<_, ()>(1)];
    pype::extract_args!(a, env, (x), {
        assert_eq!(x, 1);
    });

    let a = vec![Ok::<_, ()>(1)];
    pype::extract_args!(a, env, (&optional x), {
        assert_eq!(x, Some(1));
    });

    let a = vec![Ok::<_, ()>(1)];
    pype::extract_args!(a, env, (x, &optional y, &optional z), {
        assert_eq!((x, y, z), (1, None, None));
    });

    pype::extract_args!(a, env, _, { Ok(()) })
}
