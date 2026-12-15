<?php

declare(strict_types=1);

class IssetUndeclaredTheme {}

final class IssetUndeclaredFinalTheme {}

/** @param array<string, IssetUndeclaredTheme> $themes */
function isset_undeclared_property(
    array $themes,
    string $name,
    null|IssetUndeclaredTheme $theme,
    null|IssetUndeclaredFinalTheme $final,
): void {
    if (isset($themes[$name]->base)) {
        echo 1;
    }

    if (isset($theme->base)) {
        echo 2;
    }

    // @mago-expect analysis:non-existent-property,impossible-condition
    if (isset($final->base)) {
        echo 3;
    }
}
