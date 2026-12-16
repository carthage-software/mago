<?php

/** @param array-key $k */
function array_key($k): ?string
{
    // @mago-expect analysis:possibly-invalid-array-access
    return $k[0];
}

/** @param numeric $n */
function numeric_value($n): ?string
{
    // @mago-expect analysis:possibly-invalid-array-access
    return $n[0];
}

/** @param scalar $s */
function scalar_value($s): ?string
{
    // @mago-expect analysis:possibly-invalid-array-access
    return $s[0];
}
