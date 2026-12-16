<?php

declare(strict_types=1);

/**
 * @param numeric-string $bin
 * @param numeric-string $oct
 * @param non-empty-lowercase-string $hex
 * @param non-empty-string $formatted
 * @param non-falsy-string $sha1
 * @param non-falsy-string $md5
 * @param non-falsy-string $hash
 */
function non_empty_takes(
    string $bin,
    string $oct,
    string $hex,
    string $formatted,
    string $sha1,
    string $md5,
    string $hash,
): void {
    echo $bin . $oct . $hex . $formatted . $sha1 . $md5 . $hash;
}

function non_empty_calls(int $n, float $f, string $s, object $o): void
{
    // @mago-expect analysis:deprecated-function
    non_empty_takes(decbin($n), decoct($n), dechex($n), number_format($f), sha1($s), md5($s, true), spl_object_hash($o));
}
