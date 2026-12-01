module Quote exposing (Excerpt, excerpt, toString)


{-| A non-empty quote trimmed to at most twenty words.
-}
type Excerpt
    = Excerpt String


maxWords : Int
maxWords =
    20


excerpt : String -> Maybe Excerpt
excerpt raw =
    -- Elm's String.words returns [""] for blank strings.
    case raw |> String.words |> List.filter (not << String.isEmpty) of
        [] ->
            Nothing

        words ->
            let
                trimmed =
                    List.take maxWords words

                joined =
                    String.join " " trimmed
            in
            if List.length words > maxWords then
                Just (Excerpt (joined ++ "…"))

            else
                Just (Excerpt joined)


toString : Excerpt -> String
toString (Excerpt text) =
    text
