<?php

declare(strict_types=1);

function deprecated_since_php85(CurlHandle $handle, ReflectionMethod $method): void
{
    /** @mago-expect analysis:deprecated-function */
    curl_close($handle);
    /** @mago-expect analysis:deprecated-method */
    $method->setAccessible(true);
    /** @mago-expect analysis:deprecated-constant */
    echo DATE_RFC7231;
    /** @mago-expect analysis:deprecated-class-constant */
    echo DateTimeInterface::RFC7231;
    echo doubleval('1.5');
}
