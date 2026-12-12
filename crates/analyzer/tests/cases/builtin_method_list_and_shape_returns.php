<?php

declare(strict_types=1);

/**
 * @return list<string>
 */
function parameter_names(ReflectionFunctionAbstract $function): array
{
    return array_map(static fn(ReflectionParameter $parameter): string => $parameter->getName(), $function->getParameters());
}

function first_entry_name(ZipArchive $zip): string
{
    $stat = $zip->statIndex(0);

    return $stat === false ? '' : $stat['name'];
}
