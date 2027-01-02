<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param T $value
 *
 * @return (T is null ? never : T)
 */
function issue_3284_top_level(mixed $value): mixed
{
    if ($value === null) {
        exit(1);
    }

    return $value;
}

/**
 * @template T
 *
 * @param list<T> $values
 *
 * @return list<(T is null ? never : T)>
 */
function issue_3284_filter_list(array $values): array
{
    $out = [];
    foreach ($values as $value) {
        if ($value !== null) {
            $out[] = $value;
        }
    }

    return $out;
}

/**
 * @template T
 *
 * @param array<string, T> $values
 *
 * @return array<string, (T is null ? never : T)>
 */
function issue_3284_filter_map(array $values): array
{
    $out = [];
    foreach ($values as $key => $value) {
        if ($value !== null) {
            $out[$key] = $value;
        }
    }

    return $out;
}

/**
 * @template T
 *
 * @param T $value
 *
 * @return array{value: (T is null ? never : T)}
 */
function issue_3284_shape(mixed $value): array
{
    return ['value' => issue_3284_top_level($value)];
}

/**
 * @template T
 */
final class Issue3284Box
{
    /**
     * @param T $value
     */
    public function __construct(public mixed $value) {}
}

/**
 * @template T
 *
 * @param Issue3284Box<T> $box
 *
 * @return Issue3284Box<(T is null ? never : T)>
 */
function issue_3284_box(Issue3284Box $box): Issue3284Box
{
    return new Issue3284Box(issue_3284_top_level($box->value));
}

/**
 * @template T
 *
 * @param iterable<int, T> $values
 *
 * @return iterable<int, (T is null ? never : T)>
 */
function issue_3284_iterable(iterable $values): iterable
{
    foreach ($values as $key => $value) {
        if ($value !== null) {
            yield $key => $value;
        }
    }
}

/**
 * @template T
 *
 * @param T $value
 *
 * @return Closure(): (T is null ? never : T)
 */
function issue_3284_closure(mixed $value): Closure
{
    return static fn(): mixed => issue_3284_top_level($value);
}

/**
 * @template T
 *
 * @param list<T> $values
 *
 * @return list<(T is not null ? T : never)>
 */
function issue_3284_negated_list(array $values): array
{
    return issue_3284_filter_list($values);
}

/**
 * @template T
 *
 * @param list<array<string, T>> $rows
 *
 * @return list<array<string, (T is null ? never : T)>>
 */
function issue_3284_deep_nested(array $rows): array
{
    $out = [];
    foreach ($rows as $row) {
        $out[] = issue_3284_filter_map($row);
    }

    return $out;
}

/**
 * @phpstan-type WrappedList<V> = list<V>
 */
final class Issue3284Aliased
{
    /**
     * @template T
     *
     * @param list<T> $values
     *
     * @return WrappedList<(T is null ? never : T)>
     */
    public static function filter(array $values): array
    {
        return issue_3284_filter_list($values);
    }
}

function test_issue_3284_top_level(?string $value): string
{
    return issue_3284_top_level($value);
}

/**
 * @param list<?string> $values
 *
 * @return list<string>
 */
function test_issue_3284_list(array $values): array
{
    return issue_3284_filter_list($values);
}

/**
 * @param array<string, ?int> $values
 *
 * @return array<string, int>
 */
function test_issue_3284_map(array $values): array
{
    return issue_3284_filter_map($values);
}

/**
 * @return array{value: string}
 */
function test_issue_3284_shape(?string $value): array
{
    return issue_3284_shape($value);
}

/**
 * @param Issue3284Box<?string> $box
 *
 * @return Issue3284Box<string>
 */
function test_issue_3284_box(Issue3284Box $box): Issue3284Box
{
    return issue_3284_box($box);
}

/**
 * @param iterable<int, ?string> $values
 *
 * @return iterable<int, string>
 */
function test_issue_3284_iterable(iterable $values): iterable
{
    return issue_3284_iterable($values);
}

function test_issue_3284_closure(?string $value): string
{
    $fn = issue_3284_closure($value);

    return $fn();
}

/**
 * @param list<?string> $values
 *
 * @return list<string>
 */
function test_issue_3284_negated_list(array $values): array
{
    return issue_3284_negated_list($values);
}

/**
 * @param list<array<string, ?string>> $rows
 *
 * @return list<array<string, string>>
 */
function test_issue_3284_deep_nested(array $rows): array
{
    return issue_3284_deep_nested($rows);
}

/**
 * @param list<?string> $values
 *
 * @return list<string>
 */
function test_issue_3284_aliased(array $values): array
{
    return Issue3284Aliased::filter($values);
}

/**
 * @param list<null> $values
 *
 * @return list<never>
 */
function test_issue_3284_all_null_list(array $values): array
{
    return issue_3284_filter_list($values);
}

interface Issue3284Nested
{
    /**
     * @template T
     *
     * @param list<T> $values
     *
     * @return list<(T is null ? never : (T is false ? never : T))>
     */
    public function nestedConditional(array $values): array;

    /**
     * @template T
     *
     * @param T $value
     *
     * @return object{value: (T is null ? never : T)}
     */
    public function objectShape(mixed $value): object;
}

/**
 * @param list<string|false|null> $values
 *
 * @return list<string>
 */
function test_issue_3284_nested_conditional(Issue3284Nested $nested, array $values): array
{
    return $nested->nestedConditional($values);
}

/**
 * @return object{value: string}
 */
function test_issue_3284_object_shape(Issue3284Nested $nested, ?string $value): object
{
    return $nested->objectShape($value);
}

/**
 * @param list<?int> $values
 *
 * @return list<string>
 */
function test_issue_3284_wrong_type(array $values): array
{
    // @mago-expect analysis:invalid-return-statement
    return issue_3284_filter_list($values);
}
