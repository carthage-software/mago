<?php

declare(strict_types=1);

namespace JoinedStringsWithTextAreNotDecimalInts;

/** @param non-decimal-int-string $key */
function take(string $key): void {}

/**
 * @param array<non-decimal-int-string, int> $words
 * @param 'a'|'b' $letter
 */
function join(array $words, int $id, string $name, string $letter): void
{
    take('id:' . $id);
    take($id . ':' . $name);
    take($letter . $id);
    take("id:{$id}");
    take("{$name} ");
    take("{$letter}{$id}");

    $words['id:' . $id] = 1;
    $words["name:{$name}"] = 1;

    \Mago\confirm($words, 'non-empty-array<non-decimal-int-string, int>');

    take('1' . $id); // @mago-expect analysis:possibly-invalid-argument
    take('-' . $id); // @mago-expect analysis:possibly-invalid-argument
    take("1{$name}"); // @mago-expect analysis:possibly-invalid-argument
    take("\x31{$id}"); // @mago-expect analysis:possibly-invalid-argument
}
