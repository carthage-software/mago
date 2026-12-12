<?php

declare(strict_types=1);

/**
 * @param RegexIterator<int|string, string, Iterator<int|string, string>> $iterator
 */
function covariant_regex_wide(RegexIterator $iterator): int
{
    return iterator_count($iterator);
}

/**
 * @param RecursiveRegexIterator<int|string, string, RecursiveIterator<int|string, string>> $iterator
 */
function covariant_recursive_regex_wide(RecursiveRegexIterator $iterator): int
{
    return iterator_count($iterator);
}

/**
 * @param RegexIterator<int, string, ArrayIterator<int, string>> $iterator
 * @param RecursiveRegexIterator<int, string, RecursiveArrayIterator<int, string>> $recursive
 */
function covariant_regex_narrow(RegexIterator $iterator, RecursiveRegexIterator $recursive): int
{
    return covariant_regex_wide($iterator) + covariant_recursive_regex_wide($recursive);
}
