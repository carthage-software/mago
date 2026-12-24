<?php

declare(strict_types=1);

/** @return non-empty-string|null */
function elseif_reassign_get(string $name): null|string
{
    return $name === '' ? null : $name;
}

function elseif_reassigns_both_variables(): string
{
    if (($tag = elseif_reassign_get('a')) && ($content = elseif_reassign_get($tag))) {
        return $content;
    } elseif (($tag = elseif_reassign_get('b')) && ($content = elseif_reassign_get($tag))) {
        return $content . $tag;
    }

    return '';
}

function elseif_dead_operand(null|int $i, string $o): int
{
    if ($o === 'a') {
        return 1;
    // @mago-expect analysis:paradoxical-condition
    } elseif (($j = $i) !== null && $o === 'a') {
        return $j;
    }

    return 0;
}
