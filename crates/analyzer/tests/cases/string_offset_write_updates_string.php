<?php
/** @return 'abXd' */
function at_an_offset(): string {
    $s = "abcd";
    $s[2] = "X";
    return $s;
}

/** @return 'abcX' */
function from_the_end(): string {
    $s = "abcd";
    $s[-1] = "X";
    return $s;
}

/** @return non-empty-string */
function into_a_param(string $s): string {
    $s[0] = "X";
    return $s;
}

/** @return 'Xbcd' */
function first_byte_only(): string {
    $s = "abcd";
    $s[0] = "XYZ";
    return $s;
}

/** @return 'ab  X' */
function padded(): string {
    $s = "ab";
    $s[4] = "X";
    return $s;
}

/** @return 'aX'|'cX' */
function either(bool $b): string {
    $s = $b ? "ab" : "cd";
    $s[1] = "X";
    return $s;
}
