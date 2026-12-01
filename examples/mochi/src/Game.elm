module Game exposing (Dialogue(..), Effect(..), Event(..), Game, init, step)

import Pet
import Quote


type Dialogue
    = Silent
    | Spoke Quote.Excerpt
    | LostThought


type alias Game =
    { pet : Pet.Model
    , dialogue : Dialogue
    }


type Effect
    = None
    | FetchQuote


type Event
    = Send Pet.Msg
    | Heard (Maybe String)


init : Game
init =
    { pet = Pet.init, dialogue = Silent }


step : Event -> Game -> ( Game, Effect )
step event game =
    case event of
        Send action ->
            let
                next =
                    Pet.update action game.pet
            in
            case action of
                Pet.Talk ->
                    case game.pet of
                        Pet.Alive _ Pet.Quiet ->
                            ( { pet = next, dialogue = Silent }, FetchQuote )

                        Pet.Alive _ Pet.Thinking ->
                            ( { game | pet = next }, None )

                        Pet.Egg ->
                            ( { game | pet = next }, None )

                        Pet.Gone ->
                            ( { game | pet = next }, None )

                Pet.Tick ->
                    case game.pet of
                        Pet.Alive Pet.Starving _ ->
                            ( { pet = next, dialogue = Silent }, None )

                        Pet.Alive Pet.Full _ ->
                            ( { game | pet = next }, None )

                        Pet.Alive Pet.Peckish _ ->
                            ( { game | pet = next }, None )

                        Pet.Egg ->
                            ( { game | pet = next }, None )

                        Pet.Gone ->
                            ( { game | pet = next }, None )

                Pet.Feed ->
                    ( { game | pet = next }, None )

                Pet.Reply ->
                    ( { game | pet = next }, None )

        Heard reply ->
            case game.pet of
                Pet.Alive _ Pet.Thinking ->
                    let
                        dialogue =
                            reply
                                |> Maybe.andThen Quote.excerpt
                                |> Maybe.map Spoke
                                |> Maybe.withDefault LostThought
                    in
                    ( { pet = Pet.update Pet.Reply game.pet
                      , dialogue = dialogue
                      }
                    , None
                    )

                Pet.Alive _ Pet.Quiet ->
                    ( game, None )

                Pet.Egg ->
                    ( game, None )

                Pet.Gone ->
                    ( game, None )
